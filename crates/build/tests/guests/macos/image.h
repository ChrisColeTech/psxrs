/* The lifted image's C ABI (`lift::runner_macos_c`) for the macOS test guests: every symbol
   `lift-run` resolves from `lift-image.dylib`. A guest defines WINDOW (its guest memory's size,
   from guest address 0), optionally NONE_FROM (where a never-accessible tail starts), includes
   this, and defines `lx_runner_run`. Memory copies are guarded the way the runner's are: a fault
   is the faulting address, not a crash. Threads, guest functions and maps are not used by these
   guests, so each refuses (returns 0), which `lift-run` names. */
#include <setjmp.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>

typedef struct LxHost{
  int(*host_import)(uint32_t index,uint64_t thread,uint64_t caller,const uint64_t integers[6],
    const uint64_t vector_words[16],const uint64_t stack[4],uint64_t fs_base,uint64_t*value,
    int*integer);
}LxHost;
typedef struct LxGuestWindow{unsigned char*base;uint64_t size;uint64_t bound;}LxGuestWindow;

static unsigned char*window;
static _Thread_local sigjmp_buf guard;
static _Thread_local volatile int armed;
static _Thread_local volatile uint64_t faulted;

static void on_fault(int sig,siginfo_t*info,void*context){(void)context;
  if(armed){faulted=(uint64_t)(uintptr_t)info->si_addr;armed=0;siglongjmp(guard,1);}
  signal(sig,SIG_DFL);raise(sig);}

int lx_guest_prepare(LxGuestWindow*w){
  window=mmap(0,WINDOW,PROT_READ|PROT_WRITE,MAP_ANON|MAP_PRIVATE,-1,0);
  if(window==MAP_FAILED)return 2;
#ifdef NONE_FROM
  if(mprotect(window+NONE_FROM,WINDOW-NONE_FROM,PROT_NONE))return 3;
#endif
  struct sigaction action;memset(&action,0,sizeof action);action.sa_sigaction=on_fault;
  action.sa_flags=SA_SIGINFO;sigemptyset(&action.sa_mask);
  sigaction(SIGBUS,&action,0);sigaction(SIGSEGV,&action,0);
  w->base=window;w->size=WINDOW;w->bound=WINDOW;return 0;}

static int copy(void*to,const void*from,size_t n,uint64_t*fault){armed=1;faulted=0;
  if(sigsetjmp(guard,1)){armed=0;*fault=faulted;return 0;}
  memcpy(to,from,n);armed=0;return 1;}
int lx_host_mem_read(uint64_t a,void*to,size_t n,uint64_t*fault){return copy(to,window+a,n,fault);}
int lx_host_mem_write(uint64_t a,const void*from,size_t n,uint64_t*fault){
  return copy(window+a,from,n,fault);}

uint64_t lx_guest_spawn(uint64_t entry,uint64_t arg,const uint64_t*more,uint64_t stack,
  int detached,uint64_t*thread){(void)entry;(void)arg;(void)more;(void)stack;(void)detached;
  (void)thread;return 0;}
int lx_guest_join(uint64_t id,uint64_t*result,int*halted){(void)id;(void)result;(void)halted;
  return 0;}
int lx_guest_detach(uint64_t id){(void)id;return 0;}
void lx_guest_set_exit_hook(uint64_t entry){(void)entry;}
void lx_guest_exit(void){}
int lx_guest_call_function(uint64_t entry,const uint64_t arguments[4],uint64_t*value){
  (void)entry;(void)arguments;(void)value;return 0;}
uint64_t lx_guest_map(uint64_t hint,uint64_t size,uint64_t align){(void)hint;(void)size;
  (void)align;return 0;}
uint64_t lx_guest_reserve(uint64_t hint,uint64_t size,uint64_t align,int check){(void)hint;
  (void)size;(void)align;(void)check;return 0;}
int lx_guest_unmap(uint64_t a,uint64_t n){(void)a;(void)n;return 0;}
int lx_guest_query(uint64_t a,uint64_t n){return a+n>=a&&a+n<=WINDOW;}
/* The page really changes, as the runner's `protect_pages` does it (1 read, 2 write). */
int lx_guest_protect(uint64_t a,uint64_t n,unsigned access){
  fprintf(stderr,"asked to protect %llx %llx %u\n",(unsigned long long)a,(unsigned long long)n,
    access);
  int protection=access&2?PROT_READ|PROT_WRITE:access?PROT_READ:PROT_NONE;
  return a+n>=a&&a+n<=WINDOW&&!mprotect(window+a,n,protection);}

/* One import on guest thread `thread`, from the caller the Windows guests name: its answer in
   *value; 0 goes on, nonzero ends the run. */
__attribute__((unused)) static int call(const LxHost*host,uint32_t index,uint64_t thread,uint64_t a0,uint64_t a1,
  uint64_t a2,uint64_t a3,uint64_t a4,uint64_t a5,uint64_t*value){
  uint64_t integers[6]={a0,a1,a2,a3,a4,a5},vectors[16]={0},stack[4]={0};int integer=0;
  return host->host_import(index,thread,0x140849e89ull,integers,vectors,stack,0,value,&integer);}
