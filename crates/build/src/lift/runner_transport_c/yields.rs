//! `scePthreadYield` and `sched_yield` answered inside the image: the thread that asks gives up
//! its processor itself. The host's answer yielded the host's worker instead, while the guest
//! thread spun on its slot for the reply: a job thread polling an empty queue (Neptunia's thread
//! 104, about 900,000 yields a second) then held two cores and the transport. A macro, so that
//! its text is part of the one transport constant; it comes before `lx_host_import`.

macro_rules! yields {
    () => {
        r#"/* A run that continues into the game answers a yield here; a compared or traced run, or one
   with PSXRS_LIFT_YIELD_HOST, asks the host. */
static uint32_t yield_index[2]={UINT32_MAX,UINT32_MAX};static volatile LONG64 yield_calls[LX_THREADS];
static int answers_yield(Cpu*c,uint32_t x){if(x!=yield_index[0]&&x!=yield_index[1])return 0;SwitchToThread();
 uint64_t thread=current_thread_id();if(thread&&thread<LX_THREADS)InterlockedIncrement64(&yield_calls[thread]);c->gpr[0]=0;lx_import_return(c);return 1;}
static unsigned __stdcall report_yields(void*unused){(void)unused;static LONG64 last[LX_THREADS];for(;;){Sleep(10000);LONG64 all=0,most=0;size_t busiest=0;
 for(size_t i=1;i<LX_THREADS;i++){LONG64 now=InterlockedCompareExchange64(&yield_calls[i],0,0),n=now-last[i];last[i]=now;all+=n;if(n>most){most=n;busiest=i;}}
 char text[192];DWORD wrote;int n=snprintf(text,sizeof text,"lift image: %lld yields answered here, not by the host, in 10 s; most: %lld (thread %llu)\n",(long long)all,(long long)most,
  (unsigned long long)busiest);if(all)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}return 0;}
static void start_yields(void){if(!getenv("PSXRS_X5_CONTINUE")||getenv("PSXRS_X5_IMPORT_TRACE")||getenv("PSXRS_THREAD_TRACE")||getenv("PSXRS_LIFT_YIELD_HOST"))return;
 static const char*const names[2]={"T72hz6ffq08","6XG4B33N09g"};int found=0;
 for(size_t i=0;imports[i].slot;i++){if(imports[i].target<LX_HOST_BASE)continue;uint32_t x=(uint32_t)(imports[i].target-LX_HOST_BASE);if(strcmp(hosts[x].library,"libkernel"))continue;
  for(int k=0;k<2;k++)if(!strcmp(imports[i].nid,names[k])){yield_index[k]=x;found=1;}}
 if(found&&getenv("PSXRS_LIFT_PROGRESS")){uintptr_t report=_beginthreadex(0,0,report_yields,0,0,0);if(report)CloseHandle((HANDLE)report);}}
"#
    };
}
