//! The runner's host-exception report. It is built whole in one buffer and written with one
//! `WriteFile`, so another writer of the same log never lands inside it (`fprintf` to a shared
//! handle interleaved with `lift-run`'s trace lines). After the fault line it says where the
//! guest was: the registers as the last guest call left them, the top of the guest stack, the
//! stack words that follow a call instruction (the return addresses, innermost first; then the
//! ones left below the stack pointer by calls that already returned), and the guest memory the registers and the stack words point to (`PSXRS_LIFT_FAULT_PEEK`, hex bytes
//! per pointer; 0x40 without it). Guest memory is read with `ReadProcessMemory`, which answers
//! failure for an uncommitted page instead of faulting again.

pub const FAULT: &str = r#"#define LX_FAULT_WORDS 64
#define LX_FAULT_SCAN 1024
#define LX_FAULT_RETURNS 64
#define LX_FAULT_POINTERS 48
#define LX_FAULT_STALE 384
static volatile LONG fault_busy;
static int fault_peek(uint64_t a,void*out,size_t n){SIZE_T got=0;
 return a<LX_GUEST_BOUND&&n<=LX_GUEST_BOUND-a&&ReadProcessMemory(GetCurrentProcess(),guest_base+a,out,n,&got)&&got==n;}
/* Whether the bytes before `v` are a call: e8 rel32, or ff /2 in its 2, 3, 6 and 7 byte forms. */
static int fault_after_call(uint64_t v){unsigned char b[7];if(v<7||!fault_peek(v-7,b,7))return 0;
 if(b[2]==0xe8)return 1;int at[]={5,4,1,0};for(int i=0;i<4;i++)if(b[at[i]]==0xff&&(b[at[i]+1]&0x38)==0x10)return 1;return 0;}
static size_t fault_put(char*text,size_t size,size_t n,const char*format,...){if(n>=size)return n;va_list args;va_start(args,format);
 int more=vsnprintf(text+n,size-n,format,args);va_end(args);return more<0?n:(n+(size_t)more<size?n+(size_t)more:size-1);}
static size_t fault_memory(char*text,size_t size,size_t n,const char*name,uint64_t a,size_t peek,unsigned char*bytes){
 if(a<0x10000||!fault_peek(a,bytes,peek))return n;n=fault_put(text,size,n,"lift fault memory %s=%llx:",name,(unsigned long long)a);
 for(size_t i=0;i<peek;i++)n=fault_put(text,size,n,"%s%02x",i&&!(i&7)?" ":"",bytes[i]);return fault_put(text,size,n,"\n");}
static LONG CALLBACK report_exception(EXCEPTION_POINTERS*info){while(InterlockedExchange(&fault_busy,1))Sleep(1);
 ThreadContext*thread=thread_context();Cpu*c=thread?thread->cpu:0;const char*value=getenv("PSXRS_LIFT_FAULT_PEEK");
 size_t peek=value?(size_t)strtoull(value,0,16):0x40;if(peek>0x10000)peek=0x10000;
 size_t size=0x8000+(16+LX_FAULT_POINTERS)*(peek*3+64),n=0;char stack_text[2048];
 char*text=VirtualAlloc(0,size+peek,MEM_COMMIT|MEM_RESERVE,PAGE_READWRITE);unsigned char*bytes=(unsigned char*)text+size;
 if(!text){text=stack_text;size=sizeof(stack_text);peek=0;bytes=0;}
 uint64_t fault=info->ExceptionRecord->ExceptionInformation[1],guest=fault-(uint64_t)(uintptr_t)guest_base;
 n=fault_put(text,size,n,"lift host exception code=%lx instruction=%p access=%llu target=%llx %s=%llx thread=%llu rip=%llx source=%llx kind=%u\n",
  (unsigned long)info->ExceptionRecord->ExceptionCode,info->ExceptionRecord->ExceptionAddress,(unsigned long long)info->ExceptionRecord->ExceptionInformation[0],
  (unsigned long long)fault,guest<LX_GUEST_BOUND?"guest":"outside-guest",(unsigned long long)guest,(unsigned long long)(thread?thread->id:0),
  (unsigned long long)(c?c->rip:0),(unsigned long long)(c?c->dispatch_source:0),c?c->dispatch_kind:0);
 if(c){static const char*names[]={"rax","rcx","rdx","rbx","rsp","rbp","rsi","rdi","r8","r9","r10","r11","r12","r13","r14","r15"};
  uint64_t rsp=c->gpr[4],word=0,seen[LX_FAULT_POINTERS];size_t returns=0,pointers=0;
  n=fault_put(text,size,n,"lift fault registers (as the last guest call left them)");
  for(int i=0;i<16;i++)n=fault_put(text,size,n," %s=%llx",names[i],(unsigned long long)c->gpr[i]);
  n=fault_put(text,size,n,"\nlift fault stack rsp=%llx words=",(unsigned long long)rsp);
  for(size_t i=0;i<LX_FAULT_WORDS&&fault_peek(rsp+i*8,&word,8);i++)n=fault_put(text,size,n,"%s%llx",i?",":"",(unsigned long long)word);
  n=fault_put(text,size,n,"\nlift fault returns (rsp offset:address)");
  for(size_t i=0;i<LX_FAULT_SCAN&&returns<LX_FAULT_RETURNS&&fault_peek(rsp+i*8,&word,8);i++)if(fault_after_call(word)){
   n=fault_put(text,size,n," +%llx:%llx",(unsigned long long)(i*8),(unsigned long long)word);returns++;}
  n=fault_put(text,size,n,"\nlift fault returned (below rsp, offset:address; calls that already came back, nearest first)");
  for(size_t i=1;i<=LX_FAULT_STALE&&rsp>=i*8&&fault_peek(rsp-i*8,&word,8);i++)if(fault_after_call(word))
   n=fault_put(text,size,n," -%llx:%llx",(unsigned long long)(i*8),(unsigned long long)word);
  n=fault_put(text,size,n,"\n");
  if(peek){for(int i=0;i<16;i++)if(i!=4)n=fault_memory(text,size,n,names[i],c->gpr[i],peek,bytes);
   for(size_t i=0;i<LX_FAULT_WORDS&&pointers<LX_FAULT_POINTERS&&fault_peek(rsp+i*8,&word,8);i++){int known=fault_after_call(word);
    for(size_t j=0;j<pointers;j++)if(seen[j]==word)known=1;if(known)continue;seen[pointers++]=word;
    char name[32];snprintf(name,sizeof(name),"stack+%llx",(unsigned long long)(i*8));n=fault_memory(text,size,n,name,word,peek,bytes);}}}
 DWORD wrote=0;fflush(stderr);WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);
 if(text!=stack_text)VirtualFree(text,0,MEM_RELEASE);InterlockedExchange(&fault_busy,0);return EXCEPTION_CONTINUE_SEARCH;}
"#;
