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
 n=fault_put(text,size,n,"lift thread %s thread=%llu address=%llx class=%u rip=%llx source=%llx kind=%u\nlift thread %s registers",
  what,(unsigned long long)id,(unsigned long long)c->unsupported_address,c->unsupported_class,(unsigned long long)c->rip,(unsigned long long)c->dispatch_source,c->dispatch_kind,what);
 for(int i=0;i<16;i++)n=fault_put(text,size,n," %s=%llx",names[i],(unsigned long long)c->gpr[i]);
 n=fault_put(text,size,n,"\nlift thread %s returns (rsp offset:address)",what);
 for(size_t i=0;i<LX_FAULT_SCAN&&returns<24&&fault_peek(rsp+i*8,&word,8);i++)if(fault_after_call(word)){
  n=fault_put(text,size,n," +%llx:%llx",(unsigned long long)(i*8),(unsigned long long)word);returns++;}
 n=fault_put(text,size,n,"\n");DWORD wrote=0;fflush(stderr);WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
static unsigned __stdcall watch_threads(void*value){DWORD wait=(DWORD)(uintptr_t)value;for(;;){Sleep(wait);EnterCriticalSection(&thread_lock);
 for(size_t i=1;i<LX_THREADS;i++)if((i==1||threads[i].handle)&&threads[i].cpu&&!threads[i].done)report_thread("running",i,threads[i].cpu);
 LeaveCriticalSection(&thread_lock);}return 0;}
static void start_watch(void){const char*value=getenv("PSXRS_LIFT_WHERE");unsigned long seconds=value?strtoul(value,0,10):0;if(!seconds)return;
 uintptr_t watch=_beginthreadex(0,0,watch_threads,(void*)(uintptr_t)(seconds*1000),0,0);if(watch)CloseHandle((HANDLE)watch);}
"#;
