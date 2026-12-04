//! The mutex protocol's image side (docs/11 S7a; the host side and the word's two states are
//! `os/src/startup_mutex/image.rs`). A macro, so that its text can be part of the one transport
//! constant: it comes after `host_call` and before `lx_host_import`, which calls it.

macro_rules! mutexes {
    () => {
        r#"/* Off unless PSXRS_LIFT_MUTEX_IMAGE is set (G44: the lock word lost an owner in Neptunia; the
   host answers every mutex call until F6 replaces this). With it, a run that continues into the
   game answers an uncontended mutex lock, trylock, timed lock or unlock here, with a
   compare-and-swap on the mutex object's lock word; a call that must wait, a condition wait and
   a destroy go to the host's protocol calls (LX_MUTEX_SLOW + the call), after the word is marked
   host-managed. A run whose calls are compared or traced asks the host. The constants are os's. */
#define LX_MUTEX_WORD 0x60
#define LX_MUTEX_MAGIC 0x68
#define LX_MUTEX_KIND 0x70
#define LX_MUTEX_SEAL 0x505358524d545821ull
#define LX_MUTEX_HOST 0x8000000000000000ull
#define LX_MUTEX_RETRY 0xffffffffffffffffull
#define LX_MUTEX_SLOW 0xfffffff0u
#define LX_E_PERM 0x80020001ull
#define LX_E_DEADLK 0x8002000bull
#define LX_E_BUSY 0x80020010ull
enum{MX_LOCK,MX_TRY,MX_TIMED,MX_UNLOCK,MX_DESTROY,MX_WAIT,MX_TIMEDWAIT};
/* The console's names for them, in libkernel and libScePosix; a POSIX name answers the errno. */
typedef struct{const char*nid;int call,posix;}MutexName;
static const MutexName mutex_names[]={{"9UK1vLZQft4",MX_LOCK,0},{"upoVrzMHFeE",MX_TRY,0},{"IafI2PxcPnQ",MX_TIMED,0},{"tn3VlD0hG60",MX_UNLOCK,0},
 {"2Of0f+3mhhE",MX_DESTROY,0},{"WKAXJ4XBPQ4",MX_WAIT,0},{"BmMjYxmew1w",MX_TIMEDWAIT,0},{"7H0iTOciTLo",MX_LOCK,1},{"2Z+PpY6CaJg",MX_UNLOCK,1},
 {"K-jXhbt2gn4",MX_TRY,1},{"ltCfaGr2JGE",MX_DESTROY,1},{"Op8TBGY5KHg",MX_WAIT,1}};
#define LX_MUTEX_NAMES (sizeof mutex_names/sizeof mutex_names[0])
static struct{uint32_t x;uint32_t name;}mutex_map[2*LX_MUTEX_NAMES];static uint32_t mutex_count,mutex_low=UINT32_MAX,mutex_high;
static volatile LONG64 mutex_fast_calls[LX_THREADS];
static uint64_t mutex_posix(uint64_t r){return (r&0xffff0000ull)==0x80020000ull?r&0xffffull:r;}
/* The lock word of the mutex the handle at `pointer` names, when the host has sealed it. */
static volatile LONG64*mutex_word(uint64_t pointer,uint64_t*address){if(!pointer||(pointer&7)||pointer>LX_GUEST_SIZE-8)return 0;
 uint64_t h=*(volatile uint64_t*)(guest_base+pointer);if(h<=2||(h&7)||h>LX_GUEST_SIZE-0x80)return 0;
 if(*(volatile uint64_t*)(guest_base+h+LX_MUTEX_MAGIC)!=(LX_MUTEX_SEAL^h))return 0;*address=h;return (volatile LONG64*)(guest_base+h+LX_MUTEX_WORD);}
/* 1: answered in `result`; 0: the host's; -1: the word changed under the swap, look again. */
static int mutex_fast(int call,volatile LONG64*w,uint64_t thread,uint32_t kind,uint64_t*result){if(call>=MX_DESTROY)return 0;
 LONG64 old=*w;if((uint64_t)old&LX_MUTEX_HOST)return 0;uint64_t owner=(uint64_t)old&0xffffffffull,depth=((uint64_t)old>>32)&0x7fffffffull;
 if(call==MX_UNLOCK){if(owner!=thread){*result=LX_E_PERM;return 1;}LONG64 next=depth>1?old-(LONG64)(1ull<<32):0;
  if(InterlockedCompareExchange64(w,next,old)!=old)return -1;*result=0;return 1;}
 if(!owner){if(InterlockedCompareExchange64(w,(LONG64)(thread|(1ull<<32)),0)!=0)return -1;*result=0;return 1;}
 if(owner==thread){if(kind==2){if(depth>=0x7fffffffull)return 0;if(InterlockedCompareExchange64(w,old+(LONG64)(1ull<<32),old)!=old)return -1;*result=0;return 1;}
  if(call==MX_TRY){*result=LX_E_BUSY;return 1;}if(call==MX_LOCK&&kind==1){*result=LX_E_DEADLK;return 1;}return 0;}
 if(call==MX_TRY){*result=LX_E_BUSY;return 1;}return 0;}
/* G44: the first refused unlocks, with the word the image saw and who answered (a title asserts). */
static void mutex_refused(uint64_t thread,uint64_t pointer,uint64_t address,uint64_t seen,uint64_t result,int here){static volatile LONG shown;
 if(InterlockedIncrement(&shown)>32)return;uint64_t now=address?(uint64_t)*(volatile LONG64*)(guest_base+address+LX_MUTEX_WORD):0;char text[256];DWORD wrote;
 int n=snprintf(text,sizeof text,"lift image: mutex unlock refused %llx by the %s: thread %llu handle at %llx mutex %llx word seen %llx now %llx\n",(unsigned long long)result,
  here?"image":"host",(unsigned long long)thread,(unsigned long long)pointer,(unsigned long long)address,(unsigned long long)seen,(unsigned long long)now);
 WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
/* Hands the word to the host, keeping its owner and depth for the host to adopt. */
static void mutex_mark(volatile LONG64*w){for(;;){LONG64 old=*w;if((uint64_t)old&LX_MUTEX_HOST)return;if(InterlockedCompareExchange64(w,(LONG64)((uint64_t)old|LX_MUTEX_HOST),old)==old)return;}}
static int answers_mutex(Cpu*c,uint32_t x){if(x<mutex_low||x>mutex_high)return 0;int n=-1;for(uint32_t i=0;i<mutex_count;i++)if(mutex_map[i].x==x)n=(int)mutex_map[i].name;if(n<0)return 0;
 int call=mutex_names[n].call;uint64_t thread=current_thread_id(),result=0,pointer=c->gpr[call>=MX_WAIT?6:7],seen=0,address=0;int here=0;
 for(;;){address=0;volatile LONG64*w=mutex_word(pointer,&address);seen=w?(uint64_t)*w:0;
  if(w&&thread&&thread<LX_THREADS){int fast=mutex_fast(call,w,thread,*(volatile uint32_t*)(guest_base+address+LX_MUTEX_KIND),&result);
   if(fast<0)continue;if(fast){here=1;InterlockedIncrement64(&mutex_fast_calls[thread]);break;}}
  if(w)mutex_mark(w);uint64_t value;int integer;if(host_call(c,LX_MUTEX_SLOW+(uint32_t)call,&value,&integer))return 1;
  if(value!=LX_MUTEX_RETRY){result=value;break;}}
 if(call==MX_UNLOCK&&result)mutex_refused(thread,pointer,address,seen,result,here);
 c->gpr[0]=mutex_names[n].posix?mutex_posix(result):result;lx_import_return(c);return 1;}
static unsigned __stdcall report_mutexes(void*unused){(void)unused;static LONG64 last[LX_THREADS];for(;;){Sleep(10000);LONG64 all=0;
 for(size_t i=1;i<LX_THREADS;i++){LONG64 now=InterlockedCompareExchange64(&mutex_fast_calls[i],0,0);all+=now-last[i];last[i]=now;}
 char text[160];DWORD wrote;int n=snprintf(text,sizeof text,"lift image: %lld mutex calls answered here, not by the host, in 10 s\n",(long long)all);if(all)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}return 0;}
static void start_mutexes(void){if(!getenv("PSXRS_LIFT_MUTEX_IMAGE")||!getenv("PSXRS_X5_CONTINUE")||getenv("PSXRS_X5_IMPORT_TRACE")||getenv("PSXRS_THREAD_TRACE"))return;
 for(size_t i=0;imports[i].slot;i++){if(imports[i].target<LX_HOST_BASE)continue;uint32_t x=(uint32_t)(imports[i].target-LX_HOST_BASE);
  if(strcmp(hosts[x].library,"libkernel")&&strcmp(hosts[x].library,"libScePosix"))continue;
  for(uint32_t n=0;n<LX_MUTEX_NAMES&&mutex_count<2*LX_MUTEX_NAMES;n++){if(strcmp(imports[i].nid,mutex_names[n].nid))continue;int seen=0;
   for(uint32_t k=0;k<mutex_count;k++)seen|=mutex_map[k].x==x;if(!seen){mutex_map[mutex_count].x=x;mutex_map[mutex_count].name=n;mutex_count++;if(x<mutex_low)mutex_low=x;if(x>mutex_high)mutex_high=x;}}}
 if(mutex_count&&getenv("PSXRS_LIFT_PROGRESS")){uintptr_t report=_beginthreadex(0,0,report_mutexes,0,0,0);if(report)CloseHandle((HANDLE)report);}}
"#
    };
}
