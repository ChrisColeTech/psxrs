//! `scePthreadSelf` answered inside the image. A macro, so that its text can be part of the one
//! transport constant (`concat!` takes literals): it comes before `lx_host_import`, which calls it.

macro_rules! self_id {
    () => {
        r#"/* scePthreadSelf is the id each request carries, so a run that continues into the game answers it
   here. A run whose calls are compared or traced asks the host. Each thread counts its own, and
   PSXRS_LIFT_PROGRESS prints the counts about every ten seconds: the host's counts miss them. */
#define LX_HOST_BASE 0x7fff000000000000ull
static uint32_t self_index=UINT32_MAX;static volatile LONG64 self_calls[LX_THREADS];
static int answers_self(Cpu*c,uint32_t x){if(x!=self_index)return 0;
 uint64_t id=current_thread_id();if(!id||id>=LX_THREADS)return 0;InterlockedIncrement64(&self_calls[id]);c->gpr[0]=id;lx_import_return(c);return 1;}
static unsigned __stdcall report_self(void*unused){(void)unused;static LONG64 last[LX_THREADS];ULONGLONG then=GetTickCount64();for(;;){Sleep(10000);
 LONG64 all=0,most=0;size_t busiest=0;for(size_t i=1;i<LX_THREADS;i++){LONG64 now=InterlockedCompareExchange64(&self_calls[i],0,0),n=now-last[i];last[i]=now;all+=n;if(n>most){most=n;busiest=i;}}
 ULONGLONG now=GetTickCount64();char text[256];DWORD wrote;int n=snprintf(text,sizeof text,"lift image: %lld scePthreadSelf answered here, not by the host, in %llu ms; most: %lld (thread %llu)\n",
  (long long)all,(unsigned long long)(now-then),(long long)most,(unsigned long long)busiest);then=now;if(all)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}return 0;}
static void start_self(void){if(!getenv("PSXRS_X5_CONTINUE")||getenv("PSXRS_X5_IMPORT_TRACE")||getenv("PSXRS_THREAD_TRACE"))return;
 /* A host function's import holds LX_HOST_BASE plus its index; `imports` ends at slot 0. */
 for(size_t i=0;imports[i].slot;i++)if(imports[i].target>=LX_HOST_BASE&&!strcmp(imports[i].nid,"aI+OeCz8xrQ")){
  uint32_t x=(uint32_t)(imports[i].target-LX_HOST_BASE);if(!strcmp(hosts[x].library,"libkernel"))self_index=x;}
 if(self_index==UINT32_MAX||!getenv("PSXRS_LIFT_PROGRESS"))return;uintptr_t report=_beginthreadex(0,0,report_self,0,0,0);if(report)CloseHandle((HANDLE)report);}
"#
    };
}
