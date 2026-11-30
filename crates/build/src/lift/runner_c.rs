pub const PREFIX: &str = r#"#include "psxrs_cpu.h"
#include <windows.h>
#include <process.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#define LX_SENTINEL 0x7ffeffffffffffffull
#define LX_GUEST_SIZE 0x400000000ull
#define LX_TLS 0x200000000ull
#define LX_DATA 0x210000000ull
#define LX_STACK 0x300000000ull
#define LX_PENDING 256
#define LX_THREADS 64
#define LX_TLS_STRIDE 0x1000000ull
#define LX_STACK_STRIDE 0x4000000ull
typedef struct{uint64_t slot,target;const char*nid;}Import;
typedef struct{const char*library,*nid;}Host;
typedef struct{uint64_t id,image,file,memory,alignment;int64_t offset;}Tls;
static const char*modules[];static const Import imports[];static const Tls tls[];static const uint64_t tls_slots[];
static unsigned char*guest_base;
typedef struct{CRITICAL_SECTION lock;CONDITION_VARIABLE changed;uint64_t id;int done;char text[8192];}Pending;
typedef struct{uint64_t id,entry,arg,stack,result;int detached,done;HANDLE handle;}GuestThread;
static Pending pending[LX_PENDING];static GuestThread threads[LX_THREADS];
static CRITICAL_SECTION output_lock,thread_lock;static volatile LONG64 next_request=0,next_thread=1;
static volatile LONG lifecycle_fault;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static DWORD context_slot=TLS_OUT_OF_INDEXES;
static PVOID exception_handler;
static ThreadContext*thread_context(void){return context_slot==TLS_OUT_OF_INDEXES?0:(ThreadContext*)TlsGetValue(context_slot);}
static uint64_t current_thread_id(void){ThreadContext*value=thread_context();return value?value->id:0;}
static void output(const char*format,...){va_list args;EnterCriticalSection(&output_lock);va_start(args,format);vprintf(format,args);va_end(args);fflush(stdout);LeaveCriticalSection(&output_lock);}
void lx_trace_dispatch(Cpu*c){const char*value=getenv("PSXRS_LIFT_DISPATCH_TRACE");if(!value||strtoull(value,0,16)!=c->rip)return;fprintf(stderr,"lift dispatch thread=%llu rip=%llx gpr=",(unsigned long long)current_thread_id(),(unsigned long long)c->rip);for(int i=0;i<16;i++)fprintf(stderr,"%s%llx",i?",":"",(unsigned long long)c->gpr[i]);fprintf(stderr," r6mem=%llx,%llx,%llx r3state=%llx,%llx\n",(unsigned long long)lx_load(c,c->gpr[6],8),(unsigned long long)lx_load(c,c->gpr[6]+8,8),(unsigned long long)lx_load(c,c->gpr[6]+16,8),(unsigned long long)lx_load(c,c->gpr[3]+0x40,8),(unsigned long long)lx_load(c,c->gpr[3]+0x50,8));fflush(stderr);}
static LONG CALLBACK report_exception(EXCEPTION_POINTERS*info){ThreadContext*thread=thread_context();Cpu*c=thread?thread->cpu:0;uint64_t fault=info->ExceptionRecord->ExceptionInformation[1];fprintf(stderr,"lift host exception code=%lx address=%p access=%llu guest=%llx thread=%llu rip=%llx source=%llx kind=%u\n",
 (unsigned long)info->ExceptionRecord->ExceptionCode,info->ExceptionRecord->ExceptionAddress,(unsigned long long)info->ExceptionRecord->ExceptionInformation[0],
 (unsigned long long)(fault-(uint64_t)(uintptr_t)guest_base),(unsigned long long)(thread?thread->id:0),
 (unsigned long long)(c?c->rip:0),(unsigned long long)(c?c->dispatch_source:0),c?c->dispatch_kind:0);fflush(stderr);return EXCEPTION_CONTINUE_SEARCH;}
static int reserve_guest(void){guest_base=VirtualAlloc(0,LX_GUEST_SIZE,MEM_RESERVE,PAGE_NOACCESS);return!guest_base;}
static void*commit_guest(uint64_t a,uint64_t n,DWORD protection){return VirtualAlloc(guest_base+a,(size_t)n,MEM_COMMIT,protection);}
static void set_root(void){char p[MAX_PATH];DWORD n=GetModuleFileNameA(0,p,MAX_PATH);while(n&&p[n]!='\\')n--;
 if(n){p[n]=0;SetCurrentDirectoryA(p);}}
static uint64_t host_data(const char*n){static int ready;if(!ready){if(!commit_guest(LX_DATA,0x1000,PAGE_READWRITE))return 0;
 *(uint64_t*)(guest_base+LX_DATA)=0x595e9fbd94fda766ull;memcpy(guest_base+LX_DATA+0x100,"eboot.bin",10);
 *(uint64_t*)(guest_base+LX_DATA+0x200)=LX_DATA+0x100;*(uint32_t*)(guest_base+LX_DATA+0x208)=1;ready=1;}
 if(!strcmp(n,"f7uOxY9mM1U"))return LX_DATA;if(!strcmp(n,"djxxOmW6-aw"))return LX_DATA+0x200;
 if(!strcmp(n,"ZT4ODD2Ts9o"))return LX_DATA+0x208;if(!strcmp(n,"2sWzhYqFH4E"))return LX_DATA+0x300;return 0;}
static int map_range(uint64_t a,uint64_t n){uint64_t p=a&~0xfffull,e=(a+n+0xfff)&~0xfffull;
 return!commit_guest(p,e-p,PAGE_EXECUTE_READWRITE);}
static int load_one(const char*path){FILE*f=fopen(path,"rb");if(!f){fprintf(stderr,"open %s\n",path);return 1;}unsigned char h[28];
 if(fread(h,1,28,f)!=28||memcmp(h,"PSXNAT3",7)){fprintf(stderr,"header %s\n",path);fclose(f);return 1;}uint32_t count=*(uint32_t*)(h+24);
 for(uint32_t i=0;i<count;i++){unsigned char s[32];if(fread(s,1,32,f)!=32){fprintf(stderr,"segment header %s\n",path);return 1;}
  uint64_t a=*(uint64_t*)s,n=*(uint64_t*)(s+8),z=*(uint64_t*)(s+16);uint32_t r=*(uint32_t*)(s+28);if(z>n||map_range(a,n)){fprintf(stderr,"map %s %llx %llx\n",path,(unsigned long long)a,(unsigned long long)n);return 1;}
  unsigned char*b=malloc((size_t)n);if(!b||fread(b,1,(size_t)n,f)!=(size_t)n){free(b);fprintf(stderr,"segment data %s\n",path);return 1;}memcpy(guest_base+a,b,(size_t)z);
  for(uint32_t j=0;j<r;j++){uint64_t q[2];if(fread(q,8,2,f)!=2||q[0]+q[1]>n){free(b);return 1;}memcpy(guest_base+a+q[0],b+q[0],(size_t)q[1]);}free(b);}fclose(f);return 0;}
static int load_modules(void){for(size_t i=0;modules[i];i++)if(load_one(modules[i]))return 1;return 0;}
static int bind_imports(void){for(size_t i=0;imports[i].slot;i++){uint64_t t=imports[i].target;
 if(!t)t=host_data(imports[i].nid);if(!t)return 1;*(uint64_t*)(guest_base+imports[i].slot)=t;}return 0;}
static int setup_tls(Cpu*c,uint64_t thread){uint64_t total=0,max=0;for(size_t i=0;tls[i].id;i++){
 uint64_t n=(uint64_t)(-tls[i].offset);if(n>total)total=n;if(tls[i].id>max)max=tls[i].id;}
 size_t dto=(size_t)((total+0x10f)&~15ull),size=dto+(size_t)(max+1)*8;
  uint64_t base=LX_TLS+(thread?thread-1:0)*LX_TLS_STRIDE;unsigned char*p=commit_guest(base,size,PAGE_READWRITE);if(!p)return 1;uint64_t*dtv=(uint64_t*)(p+dto);
 for(size_t i=0;tls[i].id;i++){unsigned char*d=p+total+tls[i].offset;memcpy(d,guest_base+tls[i].image,(size_t)tls[i].file);
  dtv[tls[i].id]=base+total+tls[i].offset;}unsigned char*tcb=p+total;uint64_t gtcb=base+total;
  *(uint64_t*)tcb=gtcb;*(uint64_t*)(tcb+8)=base+dto;*(uint64_t*)(tcb+0x10)=gtcb;
  *(uint64_t*)(tcb+0x28)=0x595e9fbd94fda766ull;if(thread<=1)for(size_t i=0;tls_slots[i];i++)
  *(uint64_t*)(guest_base+tls_slots[i])=gtcb;c->fs_base=gtcb;return 0;}
static void run_at(Cpu*c,uint64_t a){c->gpr[4]-=8;lx_store(c,c->gpr[4],8,LX_SENTINEL);c->rip=a;lx_dispatch(c);}
void lx_dynamic_dispatch(Cpu*c){unsigned char*p=guest_base+c->rip;if(p[0]==0xff&&p[1]==0x25){int32_t d;
 memcpy(&d,p+2,4);c->dispatch_kind=5;c->rip=lx_load(c,c->rip+6+d,8);lx_dispatch(c);return;}lx_unsupported(c,c->rip,6);}
static int transact(uint64_t thread,const char*command,char*response){uint64_t id=(uint64_t)InterlockedIncrement64(&next_request);Pending*p=&pending[id%LX_PENDING];
 EnterCriticalSection(&p->lock);while(p->id&&!p->done)SleepConditionVariableCS(&p->changed,&p->lock,INFINITE);p->id=id;p->done=0;
 output("REQ %llx %llx %s\n",(unsigned long long)id,(unsigned long long)thread,command);
 while(!p->done)SleepConditionVariableCS(&p->changed,&p->lock,INFINITE);strcpy(response,p->text);p->id=0;WakeAllConditionVariable(&p->changed);LeaveCriticalSection(&p->lock);return 0;}
static unsigned __stdcall guest_start(void*value){GuestThread*t=value;Cpu*c=calloc(1,sizeof(Cpu));if(!c)return 1;ThreadContext context={t->id,c};if(!TlsSetValue(context_slot,&context)){free(c);return 1;}
 uint64_t slot=t->id-1,base=LX_STACK+slot*LX_STACK_STRIDE;if(!commit_guest(base,t->stack,PAGE_READWRITE)||setup_tls(c,t->id)){free(c);return 1;}
 c->memory_base=(uint64_t)(uintptr_t)guest_base;c->memory_size=LX_GUEST_SIZE;c->stack_base=base;c->stack_size=t->stack;c->gpr[4]=base+t->stack-16;c->gpr[7]=t->arg;c->mxcsr=0x1f80;run_at(c,t->entry);t->result=c->gpr[0];t->done=1;free(c);return 0;}
static int spawn_guest(uint64_t entry,uint64_t arg,uint64_t stack,int detached,uint64_t*out){if(!entry||stack<0x4000)return 1;
 EnterCriticalSection(&thread_lock);uint64_t id=(uint64_t)InterlockedIncrement64(&next_thread);if(id>=LX_THREADS){LeaveCriticalSection(&thread_lock);return 1;}
 GuestThread*t=&threads[id];memset(t,0,sizeof(*t));t->id=id;t->entry=entry;t->arg=arg;t->stack=stack;t->detached=detached;
 uintptr_t handle=_beginthreadex(0,(unsigned)stack,guest_start,t,CREATE_SUSPENDED,0);if(!handle){LeaveCriticalSection(&thread_lock);return 1;}t->handle=(HANDLE)handle;ResumeThread(t->handle);LeaveCriticalSection(&thread_lock);*out=id;return 0;}
static int join_guest(uint64_t id,uint64_t*result){if(id>=LX_THREADS||id==current_thread_id())return 1;EnterCriticalSection(&thread_lock);GuestThread*t=&threads[id];
 HANDLE h=t->handle;if(!h||t->detached){LeaveCriticalSection(&thread_lock);return 1;}LeaveCriticalSection(&thread_lock);if(WaitForSingleObject(h,INFINITE)!=WAIT_OBJECT_0)return 1;
 EnterCriticalSection(&thread_lock);*result=t->result;CloseHandle(t->handle);memset(t,0,sizeof(*t));LeaveCriticalSection(&thread_lock);return 0;}
static unsigned __stdcall service_request(void*value){char*line=value,*cursor=line;unsigned long long request,thread,a,b,c;char op[16];
 if(sscanf(cursor,"REQ %llx %llx %15s",&request,&thread,op)!=3){free(line);return 1;}cursor=strchr(cursor,' ');cursor=strchr(cursor+1,' ');cursor=strchr(cursor+1,' ')+1;
 if(!strcmp(op,"READ")&&sscanf(cursor+5,"%llx %llx",&a,&b)==2){EnterCriticalSection(&output_lock);printf("RES %llx ",request);for(size_t i=0;i<b;i++)printf("%02x",guest_base[a+i]);printf("\n");fflush(stdout);LeaveCriticalSection(&output_lock);}
 else if(!strcmp(op,"WRITE")){char*data;if(sscanf(cursor+6,"%llx %llx",&a,&b)==2&&(data=strchr(strchr(cursor+6,' ')+1,' '))){data++;for(size_t i=0;i<b;i++){unsigned v;sscanf(data+i*2,"%2x",&v);guest_base[a+i]=(unsigned char)v;}output("RES %llx OK\n",request);}}
 else if(!strcmp(op,"MAP")&&sscanf(cursor+4,"%llx %llx %llx",&a,&b,&c)>=2){if(!a)a=0x220000000ull;output("RES %llx MAPPED %llx\n",request,commit_guest(a,b,PAGE_READWRITE)?a:0);}
 else if(!strcmp(op,"SPAWN")){long priority;int detached;if(sscanf(cursor+6,"%llx %llx %llx %d %ld",&a,&b,&c,&detached,&priority)==5&&!spawn_guest(a,b,c,detached,&a))output("RES %llx CALL %llx 0\n",request,a);else output("RES %llx ERROR\n",request);}
 else if(!strcmp(op,"JOIN")&&sscanf(cursor+5,"%llx",&a)==1&&!join_guest(a,&b))output("RES %llx CALL %llx %llx\n",request,a,b);
 else if(!strcmp(op,"DETACH")&&sscanf(cursor+7,"%llx",&a)==1&&a<LX_THREADS&&threads[a].handle&&!threads[a].detached){threads[a].detached=1;output("RES %llx CALL %llx 0\n",request,a);}
 else if(!strcmp(op,"INVOKE")&&sscanf(cursor+7,"%llx %llx",&a,&b)==2&&!spawn_guest(a,b,0x100000,0,&a)&&!join_guest(a,&c))output("RES %llx CALL 0 %llx\n",request,c);
 else output("RES %llx ERROR\n",request);free(line);return 0;}
static unsigned __stdcall protocol_reader(void*unused){(void)unused;char line[16384];while(fgets(line,sizeof(line),stdin)){if(!strncmp(line,"RES ",4)){unsigned long long id;int used=0;
  if(sscanf(line,"RES %llx %n",&id,&used)==1){Pending*p=&pending[id%LX_PENDING];EnterCriticalSection(&p->lock);if(p->id==id){strncpy(p->text,line+used,sizeof(p->text)-1);p->text[strcspn(p->text,"\r\n")]=0;p->done=1;WakeAllConditionVariable(&p->changed);}LeaveCriticalSection(&p->lock);}}
 else if(!strncmp(line,"REQ ",4)){char*copy=_strdup(line);if(copy)_beginthreadex(0,0,service_request,copy,0,0);}}return 0;}
static int start_protocol(void){InitializeCriticalSection(&output_lock);InitializeCriticalSection(&thread_lock);for(size_t i=0;i<LX_PENDING;i++){InitializeCriticalSection(&pending[i].lock);InitializeConditionVariable(&pending[i].changed);}context_slot=TlsAlloc();if(context_slot==TLS_OUT_OF_INDEXES)return 1;
 exception_handler=AddVectoredExceptionHandler(0,report_exception);if(!exception_handler)return 1;uintptr_t reader=_beginthreadex(0,0,protocol_reader,0,0,0);if(!reader)return 1;CloseHandle((HANDLE)reader);return 0;}
static void stop_threads(void){for(size_t i=2;i<LX_THREADS;i++)if(threads[i].handle){WaitForSingleObject(threads[i].handle,INFINITE);CloseHandle(threads[i].handle);threads[i].handle=0;}if(exception_handler){RemoveVectoredExceptionHandler(exception_handler);exception_handler=0;}if(context_slot!=TLS_OUT_OF_INDEXES){TlsFree(context_slot);context_slot=TLS_OUT_OF_INDEXES;}}
void lx_host_import(Cpu*c,uint32_t x){if(InterlockedCompareExchange(&lifecycle_fault,0,0)){c->halted=1;return;}uint64_t rsp=c->gpr[4],caller=lx_load(c,rsp,8);char command[4096],response[8192];int n=snprintf(command,sizeof(command),"CALL %u %llx",x,(unsigned long long)caller);
 unsigned r[]={7,6,2,1,8,9};for(int i=0;i<6;i++)n+=snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)c->gpr[r[i]]);
 for(int i=0;i<8;i++){uint64_t lo=0,hi=0;memcpy(&lo,c->ymm[i].bytes,8);memcpy(&hi,c->ymm[i].bytes+8,8);n+=snprintf(command+n,sizeof(command)-n," %llx%016llx",(unsigned long long)hi,(unsigned long long)lo);}
 for(int i=0;i<4;i++)n+=snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)lx_load(c,rsp+8+i*8,8));snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)c->fs_base);
 if(transact(current_thread_id(),command,response)||!strncmp(response,"ERROR",5)){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return;}char kind;unsigned long long value;if(sscanf(response,"RETURN %c %llx",&kind,&value)!=2){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return;}
 if(kind=='I')c->gpr[0]=value;else memcpy(c->ymm[0].bytes,&value,8);}
"#;
