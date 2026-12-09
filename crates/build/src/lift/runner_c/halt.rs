//! What a guest thread other than main says when it halts by itself: an instruction or a
//! transfer the lift does not have, or a memory access outside the guest window. Main's halt
//! ends the run and is reported there (`DONE`); any other thread used to stop without a word,
//! and whatever waited for it waited for ever (Neptunia x SK's start-up job, thread 3). One
//! buffer and one `WriteFile`, like the fault report whose return-address scan it shares.
//! The same report is a developer's view of a run that does not end: with
//! `PSXRS_LIFT_WHERE=<seconds>` every running guest thread, main included, is reported at
//! that interval, with the registers and the stack as its last guest call left them.

pub const HALT: &str = r#"static void report_thread(const char*what,uint64_t id,Cpu*c){char text[4096];size_t n=0,size=sizeof(text),returns=0;uint64_t rsp=c->gpr[4],word=0;
 static const char*names[]={"rax","rcx","rdx","rbx","rsp","rbp","rsi","rdi","r8","r9","r10","r11","r12","r13","r14","r15"};
 n=fault_put(text,size,n,"lift thread %s thread=%llu address=%llx class=%u%s rip=%llx source=%llx kind=%u\nlift thread %s registers",
  what,(unsigned long long)id,(unsigned long long)c->unsupported_address,c->unsupported_class,
  c->unsupported_class==13?" (gfx address without a CPU mapping)":"",(unsigned long long)c->rip,(unsigned long long)c->dispatch_source,c->dispatch_kind,what);
 for(int i=0;i<16;i++)n=fault_put(text,size,n," %s=%llx",names[i],(unsigned long long)c->gpr[i]);
 n=fault_put(text,size,n,"\nlift thread %s returns (rsp offset:address)",what);
 for(size_t i=0;i<LX_FAULT_SCAN&&returns<24&&fault_peek(rsp+i*8,&word,8);i++)if(fault_after_call(word)){
  n=fault_put(text,size,n," +%llx:%llx",(unsigned long long)(i*8),(unsigned long long)word);returns++;}
 n=fault_put(text,size,n,"\n");DWORD wrote=0;fflush(stderr);WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
static unsigned __stdcall watch_threads(void*value){DWORD wait=(DWORD)(uintptr_t)value;for(;;){Sleep(wait);EnterCriticalSection(&thread_lock);
 for(size_t i=1;i<LX_THREADS;i++)if((i==1||threads[i].handle)&&threads[i].cpu&&!threads[i].done)report_thread("running",i,threads[i].cpu);
 LeaveCriticalSection(&thread_lock);}return 0;}
/* `PSXRS_LIFT_PROFILE=<hz>`: every 1000/hz ms the thread `rip`s are counted (a thread parked in
   an import has a 7fff... marker and is not), and every ten seconds the commonest are printed.
   A lifted function sets `rip` only at a call and a return, so a count is of where a thread
   last called or returned to: the function it is in, or its caller's site. */
#define LX_PROFILE_SLOTS 4096
static uint64_t profile_rip[LX_PROFILE_SLOTS];static uint32_t profile_count[LX_PROFILE_SLOTS],profile_thread[LX_PROFILE_SLOTS];
static unsigned __stdcall profile_threads(void*value){DWORD wait=(DWORD)(uintptr_t)value;ULONGLONG next=GetTickCount64()+10000;uint64_t samples=0,running=0;
 for(;;){Sleep(wait);EnterCriticalSection(&thread_lock);
  for(size_t i=1;i<LX_THREADS;i++)if((i==1||threads[i].handle)&&threads[i].cpu&&!threads[i].done){uint64_t rip=threads[i].cpu->rip;samples++;
   if((rip>>48)==0x7fff)continue;running++;size_t slot=(size_t)((rip*0x9e3779b97f4a7c15ull)>>52);
   for(int probe=0;probe<LX_PROFILE_SLOTS;probe++,slot=(slot+1)%LX_PROFILE_SLOTS){if(!profile_count[slot]){profile_rip[slot]=rip;profile_thread[slot]=(uint32_t)i;}
    if(profile_rip[slot]==rip&&profile_count[slot]+1){profile_count[slot]++;break;}}}
  LeaveCriticalSection(&thread_lock);
  if(GetTickCount64()<next)continue;next=GetTickCount64()+10000;
  char text[4096];size_t n=0,size=sizeof(text);
  n=fault_put(text,size,n,"lift profile: %llu thread samples, %llu of them running guest code\n",(unsigned long long)samples,(unsigned long long)running);
  for(int top=0;top<40;top++){size_t best=0;uint32_t most=0;for(size_t s=0;s<LX_PROFILE_SLOTS;s++)if(profile_count[s]>most){most=profile_count[s];best=s;}
   if(!most)break;n=fault_put(text,size,n,"lift profile: %u rip=%llx thread=%u\n",most,(unsigned long long)profile_rip[best],profile_thread[best]);profile_count[best]=0;}
  DWORD wrote=0;fflush(stderr);WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);memset(profile_count,0,sizeof profile_count);samples=running=0;}return 0;}
static void start_watch(void){const char*value=getenv("PSXRS_LIFT_WHERE");unsigned long seconds=value?strtoul(value,0,10):0;
 const char*rate=getenv("PSXRS_LIFT_PROFILE");unsigned long hz=rate?strtoul(rate,0,10):0;
 if(hz){uintptr_t profile=_beginthreadex(0,0,profile_threads,(void*)(uintptr_t)(1000/(hz>1000?1000:hz)),0,0);if(profile)CloseHandle((HANDLE)profile);}
 if(!seconds)return;
 uintptr_t watch=_beginthreadex(0,0,watch_threads,(void*)(uintptr_t)(seconds*1000),0,0);if(watch)CloseHandle((HANDLE)watch);}
"#;
