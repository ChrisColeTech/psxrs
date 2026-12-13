//! The signal handler (fault guard) and thread-halt report, then `cpu_start`/`cpu_create`
//! (aligned, portable: no x86 `fldcw`), key destructors, and the two entry points
//! `lx_guest_prepare` and `lx_runner_run`.

/// The signal handler (fault and write-tracking guard) and a thread-halt report.
pub const FAULT: &str = r#"static volatile int guest_halted;
static void report_thread(const char*what,uint64_t id,Cpu*c){
 if(c->halted==2&&c->boundary_hit)return;
 __atomic_store_n(&guest_halted,1,__ATOMIC_RELEASE);
 char text[2048];const char*names[]=
 {"rax","rcx","rdx","rbx","rsp","rbp","rsi","rdi","r8","r9","r10","r11","r12","r13","r14","r15"};size_t n=0;
 const char*why=c->unsupported_class==13?" (gfx address without a CPU mapping)":"";
 n+=(size_t)snprintf(text+n,sizeof(text)-n,"lift thread %s thread=%llu address=%llx class=%u%s rip=%llx source=%llx kind=%u\n",
  what,(unsigned long long)id,(unsigned long long)c->unsupported_address,c->unsupported_class,why,(unsigned long long)c->rip,
  (unsigned long long)c->dispatch_source,c->dispatch_kind);
 for(int i=0;i<16;i++)n+=(size_t)snprintf(text+n,sizeof(text)-n," %s=%llx",names[i],(unsigned long long)c->gpr[i]);
 n+=(size_t)snprintf(text+n,sizeof(text)-n,"\nlift thread %s stack (rsp offset:qword; a return sits above its call's frame)",what);
 for(int i=0;i<24;i++){uint64_t word=lx_load_raw(c,c->gpr[4]+(uint64_t)i*8,8);n+=(size_t)snprintf(text+n,sizeof(text)-n," +%x:%llx",i*8,(unsigned long long)word);}
 n+=(size_t)snprintf(text+n,sizeof(text)-n,"\n");fflush(stderr);write(2,text,n);}
/* Main's halt is reported when main halted by itself (an instruction, transfer or access the
   lift does not have). One the host asked for (`lx_ending`: a quit's lifecycle stop, or an
   import whose failure the host has named) is the run's end, which DONE says; the Windows
   runner reports main's halt there alone (`runner_c/halt.rs`). */
static void report_main(Cpu*c){
 if(c->halted&&!__atomic_load_n(&main_ended,__ATOMIC_ACQUIRE))report_thread("halted",1,c);}
/* A guest window fault while the host is in `lx_guest_read/write` is the host's named error; any
   other guest-window fault is a genuine guest fault, named and then re-raised (docs/13 §3.3 item 5:
   the lifted code bounds-checks every access, so this is a safety net, not a normal path). */
static void guest_signal(int sig,siginfo_t*info,void*context){(void)sig;(void)context;
 uint64_t addr=(uint64_t)(uintptr_t)info->si_addr;
 uint64_t guest=guest_base?addr-(uint64_t)(uintptr_t)guest_base:1;
 if(access_armed&&guest_base&&guest<LX_GUEST_BOUND){access_fault=addr;access_armed=0;siglongjmp(access_guard,1);}
 char message[96];int n=snprintf(message,sizeof message,
   "lift: guest fault outside a guarded access at=%llx\n",(unsigned long long)addr);
  if(n>0)write(2,message,(size_t)n);
 signal(SIGBUS,SIG_DFL);signal(SIGSEGV,SIG_DFL);raise(sig);}
static void install_signals(void){struct sigaction action;memset(&action,0,sizeof(action));
 action.sa_sigaction=guest_signal;action.sa_flags=SA_SIGINFO;sigemptyset(&action.sa_mask);
 sigaction(SIGBUS,&action,0);sigaction(SIGSEGV,&action,0);}
"#;

/// `cpu_start`/`cpu_create`, key destructors, `lx_guest_prepare` and `lx_runner_run`. Whether the
/// run goes past the startup boundary is `lx_runner_run`'s argument: the player's choice (`play`
/// always does), not a variable the Windows runner's child process was given.
pub const MAIN: &str = r#"static void cpu_start(Cpu*c){memset(c,0,sizeof(Cpu));c->mxcsr=0x9fc0;c->x87.control=0x37f;c->x87.tag=0xffff;c->gfx_resolve=lx_gfx_resolve;}
/* posix_memalign: calloc promises 16 bytes, the compiler issues 32-byte moves on Cpu.ymm. */
static void*cpu_create(uint64_t thread){(void)thread;Cpu*c=0;
 if(posix_memalign((void**)&c,_Alignof(Cpu),sizeof(Cpu)))return 0;
 if((uintptr_t)c%_Alignof(Cpu)){fprintf(stderr,"lift thread misaligned cpu=%p\n",(void*)c);exit(9);}
 cpu_start(c);return c;}
/* Each finishing thread asks the runtime for its key destructors (LX_KEY_NEXT), as on Windows. */
static void run_key_destructors(Cpu*c,uint64_t out){
 while(!c->halted&&!__atomic_load_n(&lifecycle_fault,__ATOMIC_ACQUIRE)){
  uint64_t integers[6]={out,0,0,0,0,0},vectors[16]={0},stack[4]={0},value=0;int integer=0;
  if(lx_host->host_import((uint32_t)LX_KEY_NEXT,current_thread_id(),0,integers,vectors,stack,c->fs_base,&value,&integer)){lx_ending(c);return;}
  if(!value)return;uint64_t destructor=lx_load(c,out,8);c->gpr[7]=lx_load(c,out+8,8);run_at(c,destructor);}}
int lx_guest_prepare(LxGuestWindow*window){
 if(!window){return 1;}
 guest_base=vm_reserve((uint64_t)(uintptr_t)LX_GUEST_AT,LX_GUEST_BOUND);
 if(!guest_base)return 2;
 window->base=guest_base;window->size=LX_GUEST_SIZE;window->bound=LX_GUEST_BOUND;
 if(pthread_key_create(&context_key,0))return 3;
 context_ready=1;install_signals();return 0;}
/* Versioned export: negative hook answers stop rather than resume.
   Only an explicit host end of main can return -1, never a guest halt. */
const int lx_runner_lifecycle_v2=2;
static int runner_result(const Cpu*c){
 if(__atomic_load_n(&guest_halted,__ATOMIC_ACQUIRE))return 1;
 if(c->boundary_address)return c->boundary_hit?0:1;
 if(!c->halted)return 0;
 return __atomic_load_n(&main_ended,__ATOMIC_ACQUIRE)?-1:1;}
int lx_runner_run(const LxHost*host,int continuing){
 if(!guest_base||!host)return 2;lx_host=host;
 if(load_modules())return 3;if(bind_imports())return 4;
 Cpu c;cpu_start(&c);
 if(setup_tls(&c,1))return 6;if(!commit_guest(LX_STACK,@STACK@,0))return 7;
 c.memory_base=(uint64_t)(uintptr_t)guest_base;c.memory_size=LX_GUEST_BOUND;c.stack_base=LX_STACK;
 ThreadContext main_context={1,&c};pthread_setspecific(context_key,&main_context);
 threads[1].id=1;threads[1].cpu=&c;threads[1].live=1;c.stack_size=@STACK@;c.gpr[4]=c.stack_base+c.stack_size-16;
 c.boundary_address=continuing?0:0x@BOUNDARY@ull;
 c.boundary_callsite=continuing?0:0x@CALLSITE@ull;
 for(size_t i=0;inits[i]&&!c.halted;i++){c.gpr[7]=0;c.gpr[6]=0;c.gpr[2]=0;run_at(&c,inits[i]);}
 if(!c.halted){
 uint64_t params=LX_STACK+0x100;memcpy(guest_base+params,"eboot.bin",10);uint64_t argv[4]={@ARGC@,params,0,0};
 memcpy(guest_base+params+0x20,argv,sizeof(argv));c.gpr[7]=params+0x20;c.gpr[6]=LX_SENTINEL;c.rip=0x@ENTRY@ull;
 /* Entered as a call, its return address pushed: rsp is 8 past a 16-byte boundary, as the
    console's loader leaves it (reference-matched: shadPS4 core/kernel/exec.cpp:71-80). Code
    built for that alignment (`or` for `add` on an rbp-relative address) fails without it. */
 }
 if(!c.halted)run_at(&c,c.rip);
 report_main(&c);
 __atomic_store_n(&lifecycle_fault,1,__ATOMIC_SEQ_CST);
 output("DONE %u %u %llx %llx %llx %u %llx %llx %u\n",c.halted,c.boundary_hit,
  (unsigned long long)c.boundary_address,(unsigned long long)c.boundary_callsite,
  (unsigned long long)c.unsupported_address,c.unsupported_class,(unsigned long long)c.rip,
  (unsigned long long)c.dispatch_source,c.dispatch_kind);
 if(c.unsupported_class==13)fprintf(stderr,
  "gfx address %llx has no CPU mapping: the low 40 bits are not committed guest memory\n",
  (unsigned long long)c.unsupported_address);
 if(c.halted==1&&c.unsupported_address&&c.unsupported_address<LX_GUEST_SIZE){fprintf(stderr,
  "demand target=%llx source=%llx kind=%u caller=%llx rax=%llx bytes=",
  (unsigned long long)c.unsupported_address,(unsigned long long)c.dispatch_source,c.dispatch_kind,
  (unsigned long long)lx_load(&c,c.gpr[4],8),(unsigned long long)c.gpr[0]);
  for(int i=0;i<16;i++)fprintf(stderr,"%02x",guest_base[c.unsupported_address+i]);fputc('\n',stderr);}
 return runner_result(&c);}
"#;

#[cfg(all(test, target_os = "macos"))]
#[path = "../tests/runner_main_end.rs"]
mod tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "../tests/runner_macos_lifecycle.rs"]
mod lifecycle_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "../tests/runner_mac_clock_stop.rs"]
mod clock_stop;
