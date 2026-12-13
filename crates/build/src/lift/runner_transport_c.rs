#[macro_use]
mod agc;
#[macro_use]
mod destructors;
#[macro_use]
mod gnm;
#[macro_use]
mod ending;
#[macro_use]
mod hooks;
#[macro_use]
mod host_call;
#[macro_use]
mod mappings;
#[macro_use]
mod relock;
#[macro_use]
mod sync;
#[macro_use]
mod sync_watch;
#[macro_use]
mod yields;
#[macro_use]
mod requests;
#[macro_use]
mod self_id;
#[macro_use]
mod slots;

pub const TRANSPORT: &str = concat!(
    ending!(),
    slots!(),
    hooks!(),
    r#"/* A request claims any free slot (a waiting import such as a condition wait holds its slot until
   answered, so slot id%LX_PENDING may stay taken); the reader finds the slot by its id. */
static Pending*find_slot(uint64_t id){for(size_t i=0;i<LX_PENDING;i++){Pending*q=&pending[(id+i)%LX_PENDING];if(q->id==id)return q;}return 0;}
static int transact(uint64_t thread,const char*command,char*response){uint64_t id=(uint64_t)InterlockedIncrement64(&next_request);Pending*p=0;
 EnterCriticalSection(&slot_lock);while(!(p=find_slot(0)))SleepConditionVariableCS(&slot_free,&slot_lock,INFINITE);EnterCriticalSection(&p->lock);p->done=0;p->id=id;LeaveCriticalSection(&slot_lock);
 output("REQ %llx %llx %s\n",(unsigned long long)id,(unsigned long long)thread,command);
 while(!p->done)SleepConditionVariableCS(&p->changed,&p->lock,INFINITE);strcpy(response,p->text);LeaveCriticalSection(&p->lock);
 EnterCriticalSection(&slot_lock);EnterCriticalSection(&p->lock);p->id=0;LeaveCriticalSection(&p->lock);WakeAllConditionVariable(&slot_free);LeaveCriticalSection(&slot_lock);return 0;}
"#,
    destructors!(),
    r#"/* Every guest thread's `Cpu` starts here, main's too: x87 as after `fninit` (control 0x37f, no
   register in use), and MXCSR with flush to zero and denormals are zero, whatever the thread that
   made it has set. Both values are in each title's libc (`__fe_dfl_env`): REBUILD.md.
   This is the thread that runs the guest, and its own x87 works at the guest's 64-bit precision
   (Windows starts all but main at 53 bits): `lx_x87_enter` changes only the rounding. */
static void cpu_start(Cpu*c){uint16_t host=0x37f;__asm__ volatile("fldcw %0"::"m"(host));
 memset(c,0,sizeof(Cpu));c->mxcsr=0x9fc0;c->x87.control=0x37f;c->x87.tag=0xffff;}
/* The compiler uses aligned 32-byte moves on `Cpu.ymm`, and calloc promises only 16 bytes. A block
   that is not aligned ends the run here, by name, not at some later move. */
static Cpu*cpu_create(uint64_t thread){Cpu*c=_aligned_malloc(sizeof(Cpu),_Alignof(Cpu));
 if((uintptr_t)c%_Alignof(Cpu)){fprintf(stderr,"lift thread misaligned thread=%llu cpu=%p alignment=%u\n",(unsigned long long)thread,(void*)c,(unsigned)_Alignof(Cpu));fflush(stderr);ExitProcess(9);}
 if(c)cpu_start(c);return c;}
/* Under `thread_lock`: an entry with no thread is free; spawned threads always have a handle. */
static uint64_t thread_cursor;
static uint64_t free_thread_id(void){for(uint64_t n=0;n<LX_THREADS-2;n++){uint64_t id=2+(thread_cursor+n)%(LX_THREADS-2);
 if(!threads[id].handle){thread_cursor=id-1;return id;}}return 0;}
static void free_thread(GuestThread*t){if(t->handle)CloseHandle(t->handle);memset(t,0,sizeof(*t));}
static unsigned __stdcall guest_start(void*value){GuestThread*t=value;Cpu*c=cpu_create(t->id);if(!c)return 1;ThreadContext context={t->id,c};if(!TlsSetValue(context_slot,&context)){_aligned_free(c);return 1;}
 uint64_t slot=t->id-1,base=LX_STACK+slot*LX_STACK_STRIDE;if(!commit_guest(base,t->stack,PAGE_READWRITE)||setup_tls(c,t->id)){_aligned_free(c);return 1;}
 c->memory_base=(uint64_t)(uintptr_t)guest_base;c->memory_size=LX_GUEST_BOUND;c->stack_base=base;c->stack_size=t->stack;c->gpr[4]=base+t->stack-16;c->gpr[7]=t->arg;c->gpr[6]=t->more[0];c->gpr[2]=t->more[1];c->gpr[1]=t->more[2];t->cpu=c;run_at(c,t->entry);t->result=c->gpr[0];
 /* Whether its own function came back, and not the hook or the destructors that run after it. */
 t->halted=c->halted!=0;
 /* A thread that halted by itself (not because the run is ending) says where and why. */
 if(c->halted&&!InterlockedCompareExchange(&lifecycle_fault,0,0))report_thread("halted",t->id,c);
 /* A run that is ending runs no exit hook, destructors or thread exit (G43, `ending.rs`). */
 if(InterlockedCompareExchange(&lifecycle_fault,0,0))lx_park();
 /* The thread finishes: the registered thread-destructor hook runs on it, without arguments. */
 uint64_t hook=(uint64_t)thread_exit_hook;if(hook&&!c->halted){c->gpr[7]=0;c->gpr[6]=0;c->gpr[2]=0;run_at(c,hook);}
 /* Then its thread-specific destructors; the pair lands in the lowest bytes of its stack. */
 run_key_destructors(c,base);retire_slot(t->id);EnterCriticalSection(&thread_lock);t->done=1;t->cpu=0;
 /* A detached thread is not joined, so its id is free once it has finished. */
 if(t->detached)free_thread(t);LeaveCriticalSection(&thread_lock);_aligned_free(c);return 0;}
/* `more` is the second to fourth argument of a called guest function, or null. Ids are reused:
   the next entry without a thread, round-robin from 2, so a freed id is the last to come back.
   Every pthread and every host callback (INVOKE, FUNCTION) takes one; never reusing them ended
   Neptunia's run at its 255th thread (X9-NEP). */
static int spawn_guest(uint64_t entry,uint64_t arg,const uint64_t*more,uint64_t stack,int detached,uint64_t*out){if(!entry||stack<0x4000)return 1;
 EnterCriticalSection(&thread_lock);uint64_t id=free_thread_id();if(!id){LeaveCriticalSection(&thread_lock);return 1;}InterlockedIncrement64(&next_thread);
 GuestThread*t=&threads[id];memset(t,0,sizeof(*t));t->id=id;t->entry=entry;t->arg=arg;if(more)memcpy(t->more,more,sizeof(t->more));t->stack=stack;t->detached=detached;
 uintptr_t handle=_beginthreadex(0,(unsigned)stack,guest_start,t,CREATE_SUSPENDED,0);if(!handle){LeaveCriticalSection(&thread_lock);return 1;}t->handle=(HANDLE)handle;ResumeThread(t->handle);LeaveCriticalSection(&thread_lock);*out=id;return 0;}
/* `halted`, unless it is null, says whether the thread's function halted: `result` is then only
   what was in rax. */
static int join_guest(uint64_t id,uint64_t*result,int*halted){if(id>=LX_THREADS||id==current_thread_id())return 1;EnterCriticalSection(&thread_lock);GuestThread*t=&threads[id];
 HANDLE h=t->handle;if(!h||t->detached){LeaveCriticalSection(&thread_lock);return 1;}LeaveCriticalSection(&thread_lock);if(WaitForSingleObject(h,INFINITE)!=WAIT_OBJECT_0)return 1;
 EnterCriticalSection(&thread_lock);*result=t->result;if(halted)*halted=t->halted;free_thread(t);LeaveCriticalSection(&thread_lock);return 0;}
static int detach_guest(uint64_t id){EnterCriticalSection(&thread_lock);GuestThread*t=&threads[id];int ok=t->handle&&!t->detached;
 if(ok){t->detached=1;if(t->done)free_thread(t);}LeaveCriticalSection(&thread_lock);return ok;}
static const Host hosts[];static void start_self(void);static void start_agc(void);static void start_gnm(void);static void start_yields(void);static void start_sync(void);
"#,
    mappings!(),
    requests!(),
    r#"static unsigned __stdcall protocol_reader(void*unused){(void)unused;char line[16384];while(fgets(line,sizeof(line),stdin)){if(!strncmp(line,"RES ",4)){unsigned long long id;int used=0;
 if(sscanf(line,"RES %llx %n",&id,&used)==1&&id){Pending*p=find_slot(id);if(p){EnterCriticalSection(&p->lock);if(p->id==id){strncpy(p->text,line+used,sizeof(p->text)-1);p->text[strcspn(p->text,"\r\n")]=0;p->done=1;WakeAllConditionVariable(&p->changed);}LeaveCriticalSection(&p->lock);}}}
 /* The handle is closed at once: one kept per request keeps every finished thread in the process. */
 else if(!strncmp(line,"REQ ",4)){char*copy=_strdup(line);uintptr_t service=copy?_beginthreadex(0,0,service_request,copy,0,0):0;if(service)CloseHandle((HANDLE)service);else free(copy);}}return 0;}
static int start_protocol(void){InitializeCriticalSection(&output_lock);InitializeCriticalSection(&thread_lock);InitializeCriticalSection(&slot_lock);InitializeConditionVariable(&slot_free);for(size_t i=0;i<LX_PENDING;i++){InitializeCriticalSection(&pending[i].lock);InitializeConditionVariable(&pending[i].changed);}context_slot=TlsAlloc();if(context_slot==TLS_OUT_OF_INDEXES)return 1;
 exception_handler=AddVectoredExceptionHandler(0,report_exception);if(!exception_handler)return 1;uintptr_t reader=_beginthreadex(0,0,protocol_reader,0,0,0);if(!reader)return 1;CloseHandle((HANDLE)reader);if(open_slots())return 1;start_watch();start_self();start_agc();start_gnm();start_yields();start_sync();return 0;}
/* Main has stopped and reported DONE, so the process ends, as the guest's exit ends every thread:
   a thread that has not finished (one waiting on a request lift-run no longer answers) is ended. */
static void stop_threads(void){for(size_t i=2;i<LX_THREADS;i++)if(threads[i].handle){if(WaitForSingleObject(threads[i].handle,0)!=WAIT_OBJECT_0)TerminateThread(threads[i].handle,0);WaitForSingleObject(threads[i].handle,INFINITE);CloseHandle(threads[i].handle);threads[i].handle=0;}if(exception_handler){RemoveVectoredExceptionHandler(exception_handler);exception_handler=0;}if(context_slot!=TLS_OUT_OF_INDEXES){TlsFree(context_slot);context_slot=TLS_OUT_OF_INDEXES;}}
"#,
    self_id!(),
    host_call!(),
    agc!(),
    gnm!(),
    yields!(),
    sync_watch!(),
    relock!(),
    sync!(),
    r#"static void host_import(Cpu*c,uint32_t x){if(InterlockedCompareExchange(&lifecycle_fault,0,0)){lx_ending(c);return;}if(answers_self(c,x)||answers_sync(c,x)||answers_agc(c,x)||answers_gnm(c,x)||answers_yield(c,x))return;
 uint64_t value;int integer;if(host_call(c,x,&value,&integer))return;if(integer)c->gpr[0]=value;else memcpy(c->ymm[0].bytes,&value,8);lx_import_return(c);}
/* The host's MXCSR while the host answers, the guest's again after (enter_guest). */
void lx_host_import(Cpu*c,uint32_t x){lx_mxcsr_fold(c);_mm_setcsr(host_csr);host_import(c,x);lx_mxcsr_load(c);}
"#
);
