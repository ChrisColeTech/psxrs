#[macro_use]
mod mappings;
#[macro_use]
mod self_id;
#[macro_use]
mod slots;

pub const TRANSPORT: &str = concat!(
    slots!(),
    r#"/* A request claims any free slot (a waiting import such as a condition wait holds its slot until
   answered, so slot id%LX_PENDING may stay taken); the reader finds the slot by its id. */
static Pending*find_slot(uint64_t id){for(size_t i=0;i<LX_PENDING;i++){Pending*q=&pending[(id+i)%LX_PENDING];if(q->id==id)return q;}return 0;}
static int transact(uint64_t thread,const char*command,char*response){uint64_t id=(uint64_t)InterlockedIncrement64(&next_request);Pending*p=0;
 EnterCriticalSection(&slot_lock);while(!(p=find_slot(0)))SleepConditionVariableCS(&slot_free,&slot_lock,INFINITE);EnterCriticalSection(&p->lock);p->done=0;p->id=id;LeaveCriticalSection(&slot_lock);
 output("REQ %llx %llx %s\n",(unsigned long long)id,(unsigned long long)thread,command);
 while(!p->done)SleepConditionVariableCS(&p->changed,&p->lock,INFINITE);strcpy(response,p->text);LeaveCriticalSection(&p->lock);
 EnterCriticalSection(&slot_lock);EnterCriticalSection(&p->lock);p->id=0;LeaveCriticalSection(&p->lock);WakeAllConditionVariable(&slot_free);LeaveCriticalSection(&slot_lock);return 0;}
/* A finishing thread's key destructors: the runtime's own call (import index LX_KEY_NEXT) writes
   one (destructor, value) pair at `out` per request and answers 1, until it answers 0; each
   destructor runs on this thread with its value. */
static void run_key_destructors(Cpu*c,uint64_t out){char command[256],response[8192];char kind;unsigned long long more;
 while(!c->halted&&!InterlockedCompareExchange(&lifecycle_fault,0,0)){
  snprintf(command,sizeof(command),"CALL %u 0 %llx 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 %llx",LX_KEY_NEXT,(unsigned long long)out,(unsigned long long)c->fs_base);
  if(transact(current_thread_id(),command,response)||sscanf(response,"RETURN %c %llx",&kind,&more)!=2){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return;}
  if(!more)return;uint64_t destructor=lx_load(c,out,8);c->gpr[7]=lx_load(c,out+8,8);run_at(c,destructor);}}
/* Every guest thread's `Cpu` starts here, main's too: x87 as after `fninit` (control 0x37f, no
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
static unsigned __stdcall guest_start(void*value){GuestThread*t=value;Cpu*c=cpu_create(t->id);if(!c)return 1;ThreadContext context={t->id,c};if(!TlsSetValue(context_slot,&context)){_aligned_free(c);return 1;}
 uint64_t slot=t->id-1,base=LX_STACK+slot*LX_STACK_STRIDE;if(!commit_guest(base,t->stack,PAGE_READWRITE)||setup_tls(c,t->id)){_aligned_free(c);return 1;}
 c->memory_base=(uint64_t)(uintptr_t)guest_base;c->memory_size=LX_GUEST_SIZE;c->stack_base=base;c->stack_size=t->stack;c->gpr[4]=base+t->stack-16;c->gpr[7]=t->arg;c->gpr[6]=t->more[0];c->gpr[2]=t->more[1];c->gpr[1]=t->more[2];t->cpu=c;run_at(c,t->entry);t->result=c->gpr[0];
 /* Whether its own function came back, and not the hook or the destructors that run after it. */
 t->halted=c->halted!=0;
 /* A thread that halted by itself (not because the run is ending) says where and why. */
 if(c->halted&&!InterlockedCompareExchange(&lifecycle_fault,0,0))report_thread("halted",t->id,c);
 /* The thread finishes: the registered thread-destructor hook runs on it, without arguments. */
 uint64_t hook=(uint64_t)thread_exit_hook;if(hook&&!c->halted){c->gpr[7]=0;c->gpr[6]=0;c->gpr[2]=0;run_at(c,hook);}
 /* Then its thread-specific destructors; the pair lands in the lowest bytes of its stack. */
 run_key_destructors(c,base);retire_slot(t->id);EnterCriticalSection(&thread_lock);t->done=1;t->cpu=0;LeaveCriticalSection(&thread_lock);_aligned_free(c);return 0;}
/* `more` is the second to fourth argument of a called guest function, or null. */
static int spawn_guest(uint64_t entry,uint64_t arg,const uint64_t*more,uint64_t stack,int detached,uint64_t*out){if(!entry||stack<0x4000)return 1;
 EnterCriticalSection(&thread_lock);uint64_t id=(uint64_t)InterlockedIncrement64(&next_thread);if(id>=LX_THREADS){LeaveCriticalSection(&thread_lock);return 1;}
 GuestThread*t=&threads[id];memset(t,0,sizeof(*t));t->id=id;t->entry=entry;t->arg=arg;if(more)memcpy(t->more,more,sizeof(t->more));t->stack=stack;t->detached=detached;
 uintptr_t handle=_beginthreadex(0,(unsigned)stack,guest_start,t,CREATE_SUSPENDED,0);if(!handle){LeaveCriticalSection(&thread_lock);return 1;}t->handle=(HANDLE)handle;ResumeThread(t->handle);LeaveCriticalSection(&thread_lock);*out=id;return 0;}
/* `halted`, unless it is null, says whether the thread's function halted: `result` is then only
   what was in rax. */
static int join_guest(uint64_t id,uint64_t*result,int*halted){if(id>=LX_THREADS||id==current_thread_id())return 1;EnterCriticalSection(&thread_lock);GuestThread*t=&threads[id];
 HANDLE h=t->handle;if(!h||t->detached){LeaveCriticalSection(&thread_lock);return 1;}LeaveCriticalSection(&thread_lock);if(WaitForSingleObject(h,INFINITE)!=WAIT_OBJECT_0)return 1;
 EnterCriticalSection(&thread_lock);*result=t->result;if(halted)*halted=t->halted;CloseHandle(t->handle);memset(t,0,sizeof(*t));LeaveCriticalSection(&thread_lock);return 0;}
static const Host hosts[];static void start_self(void);
"#,
    mappings!(),
    r#"static unsigned __stdcall service_request(void*value){char*line=value,*cursor=line;unsigned long long request,thread,a,b,c,d=0;char op[16];
 if(sscanf(cursor,"REQ %llx %llx %15s",&request,&thread,op)!=3){free(line);return 1;}cursor=strchr(cursor,' ');cursor=strchr(cursor+1,' ');cursor=strchr(cursor+1,' ')+1;
 if(!strcmp(op,"READ")&&sscanf(cursor+5,"%llx %llx",&a,&b)==2){EnterCriticalSection(&output_lock);printf("RES %llx ",request);for(size_t i=0;i<b;i++)printf("%02x",guest_base[a+i]);printf("\n");fflush(stdout);LeaveCriticalSection(&output_lock);}
 else if(!strcmp(op,"WRITE")){char*data;if(sscanf(cursor+6,"%llx %llx",&a,&b)==2&&(data=strchr(strchr(cursor+6,' ')+1,' '))){data++;for(size_t i=0;i<b;i++){unsigned v;sscanf(data+i*2,"%2x",&v);guest_base[a+i]=(unsigned char)v;}output("RES %llx OK\n",request);}}
 else if(!strcmp(op,"MAP")&&sscanf(cursor+4,"%llx %llx %llx %llx",&a,&b,&c,&d)>=2){a=map_place(a,b,d);output("RES %llx MAPPED %llx\n",request,a&&commit_guest(a,b,PAGE_READWRITE)?a:0);}
 else if(!strcmp(op,"UNMAP")&&sscanf(cursor+6,"%llx %llx",&a,&b)==2&&b&&a+b>=a&&a+b<=LX_GUEST_SIZE&&VirtualFree(guest_base+a,(size_t)b,MEM_DECOMMIT))output("RES %llx OK\n",request);
 else if(!strcmp(op,"PROTECT")&&sscanf(cursor+8,"%llx %llx %llx",&a,&b,&c)==3&&protect_guest(a,b,(unsigned)c))output("RES %llx OK\n",request);
 else if(!strcmp(op,"QUERY")&&sscanf(cursor+6,"%llx %llx",&a,&b)==2){int ok=a+b>=a&&a+b<=LX_GUEST_SIZE;uint64_t p=a;MEMORY_BASIC_INFORMATION m;
  while(ok&&p<a+b){if(!VirtualQuery(guest_base+p,&m,sizeof m)||m.State!=MEM_COMMIT)ok=0;else p=(uint64_t)((unsigned char*)m.BaseAddress+m.RegionSize-guest_base);}
  if(ok&&!b)ok=VirtualQuery(guest_base+a,&m,sizeof m)&&m.State==MEM_COMMIT;output("RES %llx MAPPED %d\n",request,ok);}
 else if(!strcmp(op,"BASE"))output("RES %llx BASE %llx\n",request,(unsigned long long)(uintptr_t)guest_base);
 else if(!strcmp(op,"SPAWN")){long priority;int detached;if(sscanf(cursor+6,"%llx %llx %llx %d %ld",&a,&b,&c,&detached,&priority)==5&&!spawn_guest(a,b,0,c,detached,&a))output("RES %llx CALL %llx 0\n",request,a);else output("RES %llx ERROR\n",request);}
 else if(!strcmp(op,"JOIN")&&sscanf(cursor+5,"%llx",&a)==1&&!join_guest(a,&b,0))output("RES %llx CALL %llx %llx\n",request,a,b);
 else if(!strcmp(op,"DETACH")&&sscanf(cursor+7,"%llx",&a)==1&&a<LX_THREADS&&threads[a].handle&&!threads[a].detached){threads[a].detached=1;output("RES %llx CALL %llx 0\n",request,a);}
 else if(!strcmp(op,"DTORS")&&sscanf(cursor+6,"%llx",&a)==1&&a){InterlockedExchange64(&thread_exit_hook,(LONG64)a);output("RES %llx CALL 0 0\n",request);}
 /* A function that halts has no result, so its answer is ERROR. Its thread says why on stderr. */
 else if(!strcmp(op,"INVOKE")){int halted=1;if(sscanf(cursor+7,"%llx %llx",&a,&b)==2&&!spawn_guest(a,b,0,0x100000,0,&a)&&!join_guest(a,&c,&halted)&&!halted)output("RES %llx CALL 0 %llx\n",request,c);else output("RES %llx ERROR\n",request);}
 else if(!strcmp(op,"FUNCTION")){int halted=1;uint64_t more[3];unsigned long long m0,m1,m2;if(sscanf(cursor+9,"%llx %llx %llx %llx %llx",&a,&b,&m0,&m1,&m2)==5&&(more[0]=m0,more[1]=m1,more[2]=m2,!spawn_guest(a,b,more,0x100000,0,&a))&&!join_guest(a,&c,&halted)&&!halted)output("RES %llx CALL 0 %llx\n",request,c);else output("RES %llx ERROR\n",request);}
 else output("RES %llx ERROR\n",request);free(line);return 0;}
static unsigned __stdcall protocol_reader(void*unused){(void)unused;char line[16384];while(fgets(line,sizeof(line),stdin)){if(!strncmp(line,"RES ",4)){unsigned long long id;int used=0;
 if(sscanf(line,"RES %llx %n",&id,&used)==1&&id){Pending*p=find_slot(id);if(p){EnterCriticalSection(&p->lock);if(p->id==id){strncpy(p->text,line+used,sizeof(p->text)-1);p->text[strcspn(p->text,"\r\n")]=0;p->done=1;WakeAllConditionVariable(&p->changed);}LeaveCriticalSection(&p->lock);}}}
 /* The handle is closed at once: one kept per request keeps every finished thread in the process. */
 else if(!strncmp(line,"REQ ",4)){char*copy=_strdup(line);uintptr_t service=copy?_beginthreadex(0,0,service_request,copy,0,0):0;if(service)CloseHandle((HANDLE)service);else free(copy);}}return 0;}
static int start_protocol(void){InitializeCriticalSection(&output_lock);InitializeCriticalSection(&thread_lock);InitializeCriticalSection(&slot_lock);InitializeConditionVariable(&slot_free);for(size_t i=0;i<LX_PENDING;i++){InitializeCriticalSection(&pending[i].lock);InitializeConditionVariable(&pending[i].changed);}context_slot=TlsAlloc();if(context_slot==TLS_OUT_OF_INDEXES)return 1;
 exception_handler=AddVectoredExceptionHandler(0,report_exception);if(!exception_handler)return 1;uintptr_t reader=_beginthreadex(0,0,protocol_reader,0,0,0);if(!reader)return 1;CloseHandle((HANDLE)reader);if(open_slots())return 1;start_watch();start_self();return 0;}
/* Main has stopped and reported DONE, so the process ends, as the guest's exit ends every thread:
   a thread that has not finished (one waiting on a request lift-run no longer answers) is ended. */
static void stop_threads(void){for(size_t i=2;i<LX_THREADS;i++)if(threads[i].handle){if(WaitForSingleObject(threads[i].handle,0)!=WAIT_OBJECT_0)TerminateThread(threads[i].handle,0);WaitForSingleObject(threads[i].handle,INFINITE);CloseHandle(threads[i].handle);threads[i].handle=0;}if(exception_handler){RemoveVectoredExceptionHandler(exception_handler);exception_handler=0;}if(context_slot!=TLS_OUT_OF_INDEXES){TlsFree(context_slot);context_slot=TLS_OUT_OF_INDEXES;}}
"#,
    self_id!(),
    r#"void lx_host_import(Cpu*c,uint32_t x){if(InterlockedCompareExchange(&lifecycle_fault,0,0)){c->halted=1;return;}if(answers_self(c,x))return;uint64_t rsp=c->gpr[4],caller=lx_load(c,rsp,8);
 if(lx_slots){uint64_t value;uint32_t kind;if(slot_call(c,x,caller,rsp,&value,&kind)||!kind){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return;}
  if(kind==1)c->gpr[0]=value;else memcpy(c->ymm[0].bytes,&value,8);lx_import_return(c);return;}
 char command[4096],response[8192];int n=snprintf(command,sizeof(command),"CALL %u %llx",x,(unsigned long long)caller);
 unsigned r[]={7,6,2,1,8,9};for(int i=0;i<6;i++)n+=snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)c->gpr[r[i]]);
 for(int i=0;i<8;i++){uint64_t lo=0,hi=0;memcpy(&lo,c->ymm[i].bytes,8);memcpy(&hi,c->ymm[i].bytes+8,8);n+=snprintf(command+n,sizeof(command)-n," %llx%016llx",(unsigned long long)hi,(unsigned long long)lo);}
 for(int i=0;i<4;i++)n+=snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)lx_load(c,rsp+8+i*8,8));snprintf(command+n,sizeof(command)-n," %llx",(unsigned long long)c->fs_base);
 if(transact(current_thread_id(),command,response)||!strncmp(response,"ERROR",5)){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return;}char kind;unsigned long long value;if(sscanf(response,"RETURN %c %llx",&kind,&value)!=2){InterlockedExchange(&lifecycle_fault,1);c->halted=1;return;}
 if(kind=='I')c->gpr[0]=value;else memcpy(c->ymm[0].bytes,&value,8);lx_import_return(c);}
"#
);
