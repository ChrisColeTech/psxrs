//! Guest threads on pthreads, the guest-call and mapping symbols the Rust player resolves, imports
//! through `LxHost`, and the trace/dynamic-dispatch/lost helpers.

pub const TRANSPORT: &str = r#"/* The console's gfx-tagged access resolves through the player's committed-range check; a low
   address it refuses stops the guest by name (class 13), never by dereferencing the tag. */
static uint64_t lx_gfx_resolve(uint64_t address,uint32_t size,int write){
  return (lx_host&&lx_host->resolve_gfx)?(uint64_t)lx_host->resolve_gfx(address,size,write):0;
}
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static ThreadContext*thread_context(void){return context_ready?pthread_getspecific(context_key):0;}
static uint64_t current_thread_id(void){ThreadContext*value=thread_context();return value?value->id:0;}
/* G43: once the run is ending, a guest thread other than main runs no further. Main goes back
   to `lx_runner_run` halted, and `main_ended` says the host ended it: it did not halt itself. */
static void lx_park(void){pthread_exit(0);}
static volatile int main_ended;
static void lx_ending(Cpu*c){if(c->halted)return;
 __atomic_store_n(&lifecycle_fault,1,__ATOMIC_SEQ_CST);c->halted=1;
 if(current_thread_id()!=1)lx_park();__atomic_store_n(&main_ended,1,__ATOMIC_SEQ_CST);}
#if defined(LX_MAC_CLOCK_STOP) && defined(LX_GUEST_LINKED)
/* A close signals only this image. Only the guest thread touches its Cpu or ends main. */
void lx_request_stop_v2(void){__atomic_store_n(&lifecycle_fault,1,__ATOMIC_RELEASE);}
int lx_clock_end(Cpu*c){lx_ending(c);return 1;}
#endif
/* Where a nonlocal transfer could not go on (c_unwind.rs), on stderr in one write. */
void lx_lost(const Cpu*c,uint64_t slot,uint64_t back,uint64_t site,uint32_t cls){
 const char*why=cls==8?"past the host code that called the guest":cls==9?"to or from another stack":
  cls==10?"to a place that cannot be entered":"for an unknown reason";
 char text[512];int n=snprintf(text,sizeof text,"lift transfer stopped %s: thread=%llu class=%u rip=%llx rsp=%llx; left call=%llx slot=%llx return=%llx; stopped at call=%llx slot=%llx return=%llx\n",
  why,(unsigned long long)current_thread_id(),cls,(unsigned long long)c->rip,(unsigned long long)c->gpr[4],
  (unsigned long long)c->left_site,(unsigned long long)c->left_slot,(unsigned long long)c->left_back,
  (unsigned long long)site,(unsigned long long)slot,(unsigned long long)back);
 fflush(stderr);if(n>0)write(2,text,(size_t)n);}
static int dispatch_traced(uint64_t rip){if(!lx_dispatch_trace){const char*v=getenv("PSXRS_LIFT_DISPATCH_TRACE");
 if(v)__atomic_store_n(&dispatch_address,(int64_t)strtoull(v,0,16),__ATOMIC_SEQ_CST);
 __atomic_store_n(&lx_dispatch_trace,v?2:1,__ATOMIC_SEQ_CST);}
 return lx_dispatch_trace==2&&(uint64_t)__atomic_load_n(&dispatch_address,__ATOMIC_SEQ_CST)==rip;}
void lx_trace_dispatch(Cpu*c){if(lx_dispatch_trace==1||!dispatch_traced(c->rip))return;
 fprintf(stderr,"lift dispatch thread=%llu rip=%llx gpr=",(unsigned long long)current_thread_id(),(unsigned long long)c->rip);
 for(int i=0;i<16;i++)fprintf(stderr,"%s%llx",i?",":"",(unsigned long long)c->gpr[i]);fprintf(stderr,"\n");fflush(stderr);}
/* A title's hook (translator emit_hook.rs): the player's answer, with the guest's registers. */
int lx_hook(Cpu*c,uint32_t id){if(c->halted||!lx_host||!lx_host->hook)return 0;
 if(__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE)){lx_ending(c);return 0;}
 lx_mxcsr_fold(c);int r=lx_host->hook(id,c->gpr);lx_mxcsr_load(c);
 if(r<0||__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE)){lx_ending(c);return 0;}
 return r;}
void lx_trace_instruction(Cpu*c,uint64_t rip,uint64_t flags,uint64_t r0,uint64_t r1,uint64_t r2,
 uint64_t r3,uint64_t r4,uint64_t r5,uint64_t r6,uint64_t r7){(void)c;
 fprintf(stderr,"lift instruction thread=%llu rip=%llx flags=%llx r0=%llx r1=%llx r2=%llx r3=%llx r4=%llx r5=%llx r6=%llx r7=%llx\n",
  (unsigned long long)current_thread_id(),(unsigned long long)rip,(unsigned long long)flags,(unsigned long long)r0,
  (unsigned long long)r1,(unsigned long long)r2,(unsigned long long)r3,(unsigned long long)r4,(unsigned long long)r5,
  (unsigned long long)r6,(unsigned long long)r7);fflush(stderr);}
void lx_dynamic_dispatch(Cpu*c){unsigned char*p=guest_base+c->rip;if(p[0]==0xff&&p[1]==0x25){int32_t d;
 memcpy(&d,p+2,4);c->dispatch_kind=5;c->rip=lx_load(c,c->rip+6+d,8);LX_TAIL return lx_dispatch(c);}
 if(lx_listed(c->rip))return;
 if(getenv("PSXRS_LIFT_DYNAMIC_TRACE"))fprintf(stderr,"lift dynamic unsupported thread=%llu target=%llx source=%llx kind=%u rsp=%llx return=%llx\n",
  (unsigned long long)current_thread_id(),(unsigned long long)c->rip,(unsigned long long)c->dispatch_source,
  c->dispatch_kind,(unsigned long long)c->gpr[4],(unsigned long long)lx_load(c,c->gpr[4],8));
 lx_unsupported(c,c->rip,6);}
/* One import: the fast house calls are not here (a later wave); every NID goes to the host. */
static void host_import_call(Cpu*c,uint32_t x){uint64_t integers[6]={c->gpr[7],c->gpr[6],c->gpr[2],c->gpr[1],c->gpr[8],c->gpr[9]};
 uint64_t vector_words[16]={0},stack[4]={0},value,thread=current_thread_id();
 for(int i=0;i<8;i++)memcpy(vector_words+2*i,c->ymm[i].bytes,16);
 uint64_t rsp=c->gpr[4],caller=lx_load(c,rsp,8),slot=rsp+8;for(int i=0;i<4;i++){if(!lx_range(c,slot+(uint64_t)i*8,8))return;stack[i]=lx_load(c,slot+(uint64_t)i*8,8);}
 if(__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE)){lx_ending(c);return;}
 int integer=0;if(lx_host->host_import(x,thread,caller,integers,vector_words,stack,c->fs_base,&value,&integer)){lx_ending(c);return;}
 if(integer)c->gpr[0]=value;else memcpy(c->ymm[0].bytes,&value,8);lx_import_return(c);}
/* The guest's flags reach MXCSR before the host answers, and its own are cleared after. */
void lx_host_import(Cpu*c,uint32_t x){lx_mxcsr_fold(c);host_import_call(c,x);lx_mxcsr_load(c);}
/* Guest threads, one per pthread. Ids are reused round-robin from 2; main is 1. */
typedef struct{uint64_t id,entry,arg,more[3],stack,result;int halted,detached,done,live;pthread_t pthread;Cpu*cpu;}GuestThread;
static GuestThread threads[LX_THREADS];static volatile int64_t thread_exit_hook,next_thread=1;
static uint64_t thread_cursor=1;
static uint64_t claim_thread(void){uint64_t id=0;for(uint64_t n=0;n<LX_THREADS-2;n++){
 uint64_t at=2+(thread_cursor+n)%(LX_THREADS-2);
 if(!__atomic_load_n(&threads[at].live,__ATOMIC_ACQUIRE)){thread_cursor=at-1;__atomic_store_n(&threads[at].live,1,__ATOMIC_RELEASE);id=at;break;}}
 return id;}
static void free_thread(GuestThread*t){memset(t,0,sizeof(*t));}
/* A guest thread is over: its slot is done, and freed now when no one will join it. */
static void thread_done(GuestThread*t){pthread_mutex_lock(&thread_lock);t->done=1;t->cpu=0;
 if(t->detached)free_thread(t);pthread_mutex_unlock(&thread_lock);}
static uint64_t stack_base(uint64_t id){return LX_STACK+(id-1)*LX_STACK_STRIDE;}
static void report_thread(const char*what,uint64_t id,Cpu*c);
static void*cpu_create(uint64_t thread);static void cpu_start(Cpu*c);
static void run_key_destructors(Cpu*c,uint64_t out);
/* Every spawned thread finishes on itself, whether its entry returned or it called
   `scePthreadExit`: the exit hook (libc's thread-local destructors), its key destructors, then
   its slot and its `Cpu` go. */
static void thread_finish(GuestThread*t,Cpu*c,uint64_t base){
 uint64_t hook=(uint64_t)__atomic_load_n(&thread_exit_hook,__ATOMIC_ACQUIRE);if(hook&&!c->halted){
  c->gpr[7]=0;c->gpr[6]=0;c->gpr[2]=0;run_at(c,hook);}
 run_key_destructors(c,base);thread_done(t);free(c);}
static void*guest_start(void*value){GuestThread*t=value;Cpu*c=cpu_create(t->id);
 if(!c){thread_done(t);return 0;}
 ThreadContext context={t->id,c};pthread_setspecific(context_key,&context);
 uint64_t base=stack_base(t->id);
 if(!commit_guest(base,t->stack,0)||setup_tls(c,t->id)){thread_done(t);free(c);return 0;}
 c->memory_base=(uint64_t)(uintptr_t)guest_base;c->memory_size=LX_GUEST_BOUND;c->stack_base=base;c->stack_size=t->stack;
 c->gpr[4]=base+t->stack-16;c->gpr[7]=t->arg;c->gpr[6]=t->more[0];c->gpr[2]=t->more[1];c->gpr[1]=t->more[2];
 t->cpu=c;run_at(c,t->entry);t->result=c->gpr[0];t->halted=c->halted!=0;
 if(c->halted)report_thread("halted",t->id,c);
 if(__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE))lx_park();
 thread_finish(t,c,base);return 0;}
/* The slot is claimed, filled and started under `thread_lock`, and stays `live` until it is freed:
   an id (and the guest stack and TLS it names) is never given to a second running thread. */
uint64_t lx_guest_spawn(uint64_t entry,uint64_t arg,const uint64_t*more,uint64_t stack,
 int detached,uint64_t*thread){if(!entry||stack<0x4000)return 0;pthread_mutex_lock(&thread_lock);
 uint64_t id=claim_thread();if(!id){pthread_mutex_unlock(&thread_lock);return 0;}
 GuestThread*t=&threads[id];memset(t,0,sizeof(*t));t->live=1;t->id=id;t->entry=entry;t->arg=arg;
 t->stack=stack;t->detached=detached;if(more)memcpy(t->more,more,sizeof(t->more));
 __atomic_add_fetch(&next_thread,1,__ATOMIC_SEQ_CST);
 pthread_attr_t attr;pthread_attr_init(&attr);if(detached)pthread_attr_setdetachstate(&attr,PTHREAD_CREATE_DETACHED);
 int result=pthread_create(&t->pthread,&attr,guest_start,t);pthread_attr_destroy(&attr);
 if(result)free_thread(t);pthread_mutex_unlock(&thread_lock);if(result)return 0;
 *thread=id;return 1;}
int lx_guest_join(uint64_t id,uint64_t*result,int*halted){if(id>=LX_THREADS||id==current_thread_id())return 0;
 pthread_t pthread;pthread_mutex_lock(&thread_lock);GuestThread*t=&threads[id];pthread=t->pthread;
 int joinable=t->pthread&&!t->detached;pthread_mutex_unlock(&thread_lock);if(!joinable)return 0;
 if(pthread_join(pthread,0))return 0;pthread_mutex_lock(&thread_lock);*result=t->result;
 if(halted)*halted=t->halted;free_thread(t);pthread_mutex_unlock(&thread_lock);return 1;}
int lx_guest_detach(uint64_t id){if(id>=LX_THREADS)return 0;pthread_mutex_lock(&thread_lock);
 GuestThread*t=&threads[id];if(!t->pthread||t->detached){pthread_mutex_unlock(&thread_lock);return 0;}
 t->detached=1;pthread_detach(t->pthread);if(t->done)free_thread(t);pthread_mutex_unlock(&thread_lock);return 1;}
void lx_guest_set_exit_hook(uint64_t entry){__atomic_store_n(&thread_exit_hook,(int64_t)entry,__ATOMIC_SEQ_CST);}
/* `scePthreadExit` ends the calling guest thread: it never returns to its import. A spawned
   thread first finishes as one whose entry returned (`thread_finish`, on its stack below the
   call), so a detached one's slot is freed and its `Cpu` goes; main, or a run that is ending,
   just stops. */
void lx_guest_exit(void){ThreadContext*v=thread_context();Cpu*c=v?v->cpu:0;uint64_t id=v?v->id:0;
 GuestThread*t=id>1&&id<LX_THREADS?&threads[id]:0;
 if(c&&t&&t->cpu==c&&!__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE)){
  c->gpr[4]=(c->gpr[4]-128)&~15ull;thread_finish(t,c,stack_base(id));pthread_exit(0);}
 if(c)c->halted=1;pthread_exit(0);}
int lx_guest_call_function(uint64_t entry,const uint64_t arguments[4],uint64_t*value){
 ThreadContext*v=thread_context();if(!v||!v->cpu||v->cpu->halted||!entry)return 0;
 Cpu*c=v->cpu;Cpu saved;memcpy(&saved,c,sizeof(Cpu));
 c->gpr[4]=(c->gpr[4]-128)&~15ull;c->gpr[7]=arguments[0];c->gpr[6]=arguments[1];c->gpr[2]=arguments[2];
 c->gpr[1]=arguments[3];run_at(c,entry);*value=c->gpr[0];if(c->halted)return 0;memcpy(c,&saved,sizeof(Cpu));return 1;}
static int64_t map_next=(int64_t)LX_MAP;
static uint64_t map_place(uint64_t hint,uint64_t size,uint64_t align){
 if(align<0x4000||(align&(align-1)))align=0x4000;size=(size+0x3fffull)&~0x3fffull;
 if(hint>=LX_GUEST_SIZE)return hint+size>hint&&hint+size<=LX_GUEST_BOUND?hint:0;
 for(;;){int64_t next=__atomic_load_n(&map_next,__ATOMIC_SEQ_CST);uint64_t base=hint?hint:(uint64_t)(next+align-1)&~(align-1),end=base+size;
  if(end<base||end>LX_GUEST_SIZE)return 0;uint64_t want=end>(uint64_t)next&&base>=LX_MAP?end:(uint64_t)next;
  if(want==(uint64_t)next||__atomic_compare_exchange_n(&map_next,&next,(int64_t)want,0,__ATOMIC_SEQ_CST,__ATOMIC_SEQ_CST))return base;}}
uint64_t lx_guest_map(uint64_t hint,uint64_t size,uint64_t align){uint64_t a=map_place(hint,size,align);
 return a&&commit_guest(a,size,0)?a:0;}
uint64_t lx_guest_reserve(uint64_t hint,uint64_t size,uint64_t align,int check){
 if(check&&any_committed(hint,size))return 0;return map_place(hint,size,align);}
int lx_guest_unmap(uint64_t a,uint64_t n){return n&&a+n>=a&&a+n<=LX_GUEST_BOUND&&decommit_guest(a,n);}
int lx_guest_protect(uint64_t a,uint64_t n,unsigned access){return protect_pages(a,n,access);}
int lx_guest_query(uint64_t a,uint64_t n){uint64_t end=a+n;if(!n||end<a||end>LX_GUEST_BOUND)return 0;
 for(uint64_t p=a&~0x3fffull;p<end;p+=0x4000)if(!page_committed(p))return 0;return 1;}
"#;

#[cfg(all(test, target_os = "macos"))]
#[path = "../tests/runner_exit.rs"]
mod tests;
