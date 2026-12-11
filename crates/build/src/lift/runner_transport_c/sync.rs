//! F6 (docs/12 §3 F6, docs/waves/RUNTIME-LANE.md): every mutex and condition answered inside the
//! image, with one truth per object, the word in its guest slot. A held mutex blocks in the
//! runner (`WaitOnAddress`), never in the host; nothing is handed between image and host. The
//! host only makes objects (init, a static initializer's first use) and destroys them. A run
//! uses this or os's implementation from start to end, never both. A macro, so that its text is
//! part of the one transport constant; it comes after `host_call` and before `lx_host_import`.

macro_rules! sync {
    () => {
        r#"/* On in every run that continues into the game and is not compared or traced, unless
   PSXRS_LIFT_SYNC_HOST asks for os's implementation (a whole run, never mixed). The slot's words
   are os's:
   mutex: +0x60 owner thread id (bits 0-31) and CONTENDED (bit 32), +0x68 seal, +0x70 type,
   +0x74 depth (the owner's alone); condition: +0x60 sequence (32 bits), +0x68 seal. */
#define LX_SYNC_WORD 0x60
#define LX_SYNC_MAGIC 0x68
#define LX_SYNC_KIND 0x70
#define LX_SYNC_DEPTH 0x74
#define LX_SYNC_MUTEX 0x505358524d545821ull
#define LX_SYNC_COND 0x50535852434e4421ull
#define LX_SYNC_CONTENDED 0x100000000ull
#define LX_SYNC_OWNER 0xffffffffull
/* The host's calls that make a static mutex (+0) or condition (+1). */
#define LX_SYNC_MAKE 0xfffffff0u
#define SY_PERM 0x80020001ull
#define SY_DEADLK 0x8002000bull
#define SY_BUSY 0x80020010ull
#define SY_INVAL 0x80020016ull
#define SY_TIMEDOUT 0x8002003cull
enum{SY_LOCK,SY_TRY,SY_TIMED,SY_UNLOCK,SY_DESTROY,SY_WAIT,SY_TIMEDWAIT,SY_SIGNAL,SY_BROADCAST};
typedef struct{const char*nid;int call,posix;}SyncName;
static const SyncName sync_names[]={{"9UK1vLZQft4",SY_LOCK,0},{"upoVrzMHFeE",SY_TRY,0},{"IafI2PxcPnQ",SY_TIMED,0},{"tn3VlD0hG60",SY_UNLOCK,0},
 {"2Of0f+3mhhE",SY_DESTROY,0},{"WKAXJ4XBPQ4",SY_WAIT,0},{"BmMjYxmew1w",SY_TIMEDWAIT,0},{"kDh-NfxgMtE",SY_SIGNAL,0},{"JGgj7Uvrl+A",SY_BROADCAST,0},
 {"7H0iTOciTLo",SY_LOCK,1},{"2Z+PpY6CaJg",SY_UNLOCK,1},{"K-jXhbt2gn4",SY_TRY,1},{"ltCfaGr2JGE",SY_DESTROY,1},{"Op8TBGY5KHg",SY_WAIT,1},
 {"mkx2fVhNMsg",SY_BROADCAST,1},{"2MOy+rUfuhQ",SY_SIGNAL,1}};
#define LX_SYNC_NAMES (sizeof sync_names/sizeof sync_names[0])
static struct{uint32_t x,name;}sync_map[2*LX_SYNC_NAMES];static uint32_t sync_count,sync_low=UINT32_MAX,sync_high;
static volatile LONG64 sync_calls[LX_THREADS],sync_sleeps[LX_THREADS];
typedef BOOL(WINAPI*SyncWait)(volatile VOID*,PVOID,SIZE_T,DWORD);typedef VOID(WINAPI*SyncWake)(PVOID);
static SyncWait sync_wait_on;static SyncWake sync_wake_one,sync_wake_all;
/* QPC ticks `micro` microseconds from now; UINT64_MAX when that overflows (no deadline). */
static uint64_t sync_deadline(uint64_t micro){LARGE_INTEGER f,now;QueryPerformanceFrequency(&f);QueryPerformanceCounter(&now);
 if(micro>UINT64_MAX/(uint64_t)f.QuadPart)return UINT64_MAX;uint64_t add=micro*(uint64_t)f.QuadPart/1000000ull;
 return add>UINT64_MAX-(uint64_t)now.QuadPart?UINT64_MAX:(uint64_t)now.QuadPart+add;}
/* Milliseconds left before `deadline`, rounded up; 0 once it has passed; INFINITE for none. */
static DWORD sync_left(uint64_t deadline){if(deadline==UINT64_MAX)return INFINITE;LARGE_INTEGER f,now;QueryPerformanceFrequency(&f);QueryPerformanceCounter(&now);
 if((uint64_t)now.QuadPart>=deadline)return 0;uint64_t ms=((deadline-(uint64_t)now.QuadPart)*1000ull+(uint64_t)f.QuadPart-1)/(uint64_t)f.QuadPart;
 return ms>=INFINITE?INFINITE-1:(DWORD)ms;}
/* The object a handle names: 1 with `*object`, 0 for none (EINVAL), -1 when the run is ending.
   A static initializer (up to `statics`, -1 for none) is made by the host first; `make` says
   which kind, and the handle must be the call's first argument. */
static int sync_object(Cpu*c,uint64_t pointer,uint64_t seal,int statics,uint32_t make,uint64_t*object){
 if(!pointer||(pointer&7)||pointer>LX_GUEST_SIZE-8)return 0;uint64_t h=*(volatile uint64_t*)(guest_base+pointer);
 if(statics>=0&&h<=(uint64_t)statics){uint64_t value;int integer;if(host_call(c,LX_SYNC_MAKE+make,&value,&integer))return -1;h=value;}
 if(h<8||(h&7)||h>LX_GUEST_SIZE-0x80||*(volatile uint64_t*)(guest_base+h+LX_SYNC_MAGIC)!=(seal^h))return 0;*object=h;return 1;}
static volatile LONG64*sync_word(uint64_t m){return (volatile LONG64*)(guest_base+m+LX_SYNC_WORD);}
/* A wait that has lasted LX_SYNC_SLOW ms says so once, with what it waits on (sleeps are cut to
   that length so that it can look; a timed wait keeps its own deadline). */
#define LX_SYNC_SLOW 5000u
static void sync_slow(const char*what,uint64_t object,uint64_t value,uint64_t seen,uint64_t m,uint64_t word){char text[256];DWORD wrote;
 int n=snprintf(text,sizeof text,"lift image: F6 %s wait over 5 s: thread %llu object %llx value %llx seen %llx mutex %llx word %llx\n",what,(unsigned long long)current_thread_id(),
  (unsigned long long)object,(unsigned long long)value,(unsigned long long)seen,(unsigned long long)m,(unsigned long long)word);WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
static volatile uint32_t*sync_depth(uint64_t m){return (volatile uint32_t*)(guest_base+m+LX_SYNC_DEPTH);}
/* os's lock rules: a free mutex is taken; its owner takes a recursive one again, gets EDEADLK
   from an errorcheck or adaptive lock and BUSY from a trylock, and otherwise waits (a timed lock
   to its deadline, a normal lock for ever); another thread's trylock is BUSY. */
static uint64_t sync_lock(uint64_t m,uint64_t id,int call,uint64_t deadline){volatile LONG64*w=sync_word(m);
 uint32_t kind=*(volatile uint32_t*)(guest_base+m+LX_SYNC_KIND);int slept=0,told=0;ULONGLONG since=GetTickCount64();
 for(;;){LONG64 old=*w;uint64_t owner=(uint64_t)old&LX_SYNC_OWNER;
  if(!owner){LONG64 next=(LONG64)(id|(slept?LX_SYNC_CONTENDED:0));if(InterlockedCompareExchange64(w,next,old)!=old)continue;*sync_depth(m)=1;return 0;}
  if(owner==id){if(kind==2){if(*sync_depth(m)<UINT32_MAX)(*sync_depth(m))++;return 0;}if(call==SY_TRY)return SY_BUSY;if(call==SY_LOCK&&(kind==1||kind==4))return SY_DEADLK;}
  else if(call==SY_TRY)return SY_BUSY;
  if(!((uint64_t)old&LX_SYNC_CONTENDED)){LONG64 marked=(LONG64)((uint64_t)old|LX_SYNC_CONTENDED);if(InterlockedCompareExchange64(w,marked,old)!=old)continue;old=marked;}
  DWORD ms=sync_left(deadline);if(!ms)return SY_TIMEDOUT;uint64_t t=current_thread_id();if(t<LX_THREADS)InterlockedIncrement64(&sync_sleeps[t]);
  sync_wait_on(w,&old,8,ms<LX_SYNC_SLOW?ms:LX_SYNC_SLOW);slept=1;
  if(!told&&GetTickCount64()-since>=LX_SYNC_SLOW){told=1;sync_slow("mutex",m,(uint64_t)*w,(uint64_t)old,m,(uint64_t)*w);}}}
/* G44's watch: the first refused unlocks, with the word (a title asserts on one). */
static void sync_refused(uint64_t id,uint64_t m,uint64_t word){static volatile LONG shown;if(InterlockedIncrement(&shown)>32)return;char text[192];DWORD wrote;
 int n=snprintf(text,sizeof text,"lift image: mutex unlock refused 80020001 by the image (F6): thread %llu mutex %llx word %llx\n",(unsigned long long)id,(unsigned long long)m,
  (unsigned long long)word);WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
/* Not the owner (or free): EPERM. A recursive one held again is released once. */
static uint64_t sync_unlock(uint64_t m,uint64_t id){volatile LONG64*w=sync_word(m);if(((uint64_t)*w&LX_SYNC_OWNER)!=id)return SY_PERM;
 if(*sync_depth(m)>1){(*sync_depth(m))--;return 0;}*sync_depth(m)=0;LONG64 was=InterlockedExchange64(w,0);
 if((uint64_t)was&LX_SYNC_CONTENDED)sync_wake_one((PVOID)w);return 0;}
/* The caller must hold the mutex (EPERM). It lets go of it fully, sleeps until a signal changes
   the sequence or the deadline passes (ETIMEDOUT), and holds it again at its depth either way. */
static uint64_t sync_wait(uint64_t cv,uint64_t m,uint64_t id,uint64_t deadline){if(((uint64_t)*sync_word(m)&LX_SYNC_OWNER)!=id)return SY_PERM;
 volatile LONG*seq=(volatile LONG*)(guest_base+cv+LX_SYNC_WORD);LONG seen=*seq;uint32_t depth=*sync_depth(m);*sync_depth(m)=1;sync_unlock(m,id);
 uint64_t result=0;int told=0;ULONGLONG since=GetTickCount64();
 while(*seq==seen){DWORD ms=sync_left(deadline);if(!ms){result=SY_TIMEDOUT;break;}uint64_t t=current_thread_id();
  if(t<LX_THREADS)InterlockedIncrement64(&sync_sleeps[t]);sync_wait_on(seq,&seen,4,ms<LX_SYNC_SLOW?ms:LX_SYNC_SLOW);
  if(!told&&GetTickCount64()-since>=LX_SYNC_SLOW){told=1;sync_slow("condition",cv,(uint64_t)(uint32_t)*seq,(uint64_t)(uint32_t)seen,m,(uint64_t)*sync_word(m));}}
 sync_lock(m,id,SY_LOCK,UINT64_MAX);*sync_depth(m)=depth;return result;}
static void sync_wake(uint64_t cv,int all){volatile LONG*seq=(volatile LONG*)(guest_base+cv+LX_SYNC_WORD);InterlockedIncrement(seq);
 if(all)sync_wake_all((PVOID)seq);else sync_wake_one((PVOID)seq);}
/* 1: answered (or the thread halted); 0: the host's (a destroy of a mutex nobody holds). */
static int answers_sync(Cpu*c,uint32_t x){if(x<sync_low||x>sync_high)return 0;int n=-1;for(uint32_t i=0;i<sync_count;i++)if(sync_map[i].x==x)n=(int)sync_map[i].name;if(n<0)return 0;
 int call=sync_names[n].call,got;uint64_t id=current_thread_id(),result=SY_INVAL,a=0,b=0;
 switch(call){
 case SY_LOCK:case SY_TRY:case SY_TIMED:got=sync_object(c,c->gpr[7],LX_SYNC_MUTEX,1,0,&a);if(got<0)return 1;
  if(got)result=sync_lock(a,id,call,call==SY_TIMED?sync_deadline((uint32_t)c->gpr[6]):UINT64_MAX);break;
 case SY_UNLOCK:{uint64_t p=c->gpr[7],h=p&&!(p&7)&&p<=LX_GUEST_SIZE-8?*(volatile uint64_t*)(guest_base+p):2;
  if(h<=1)result=SY_PERM;else if(sync_object(c,p,LX_SYNC_MUTEX,-1,0,&a)>0){result=sync_unlock(a,id);if(result==SY_PERM)sync_refused(id,a,(uint64_t)*sync_word(a));}break;}
 case SY_DESTROY:if(sync_object(c,c->gpr[7],LX_SYNC_MUTEX,-1,0,&a)<=0||!((uint64_t)*sync_word(a)&LX_SYNC_OWNER))return 0;result=SY_BUSY;break;
 case SY_WAIT:case SY_TIMEDWAIT:got=sync_object(c,c->gpr[7],LX_SYNC_COND,0,1,&a);if(got<0)return 1;
  if(got&&sync_object(c,c->gpr[6],LX_SYNC_MUTEX,-1,0,&b)>0){uint64_t timeout=call==SY_TIMEDWAIT?c->gpr[2]:UINT64_MAX;
   result=sync_wait(a,b,id,timeout==UINT64_MAX?UINT64_MAX:sync_deadline(timeout));watch_wait(a,sync_caller(c),timeout,result==SY_TIMEDOUT);}break;
 case SY_SIGNAL:case SY_BROADCAST:got=sync_object(c,c->gpr[7],LX_SYNC_COND,0,1,&a);if(got<0)return 1;if(got){sync_wake(a,call==SY_BROADCAST);watch_signal(a);result=0;}break;}
 if(id&&id<LX_THREADS)InterlockedIncrement64(&sync_calls[id]);c->gpr[0]=sync_names[n].posix&&(result&0xffff0000ull)==0x80020000ull?result&0xffffull:result;
 lx_import_return(c);return 1;}
static unsigned __stdcall report_sync(void*unused){(void)unused;static LONG64 last[LX_THREADS],slept[LX_THREADS];for(;;){Sleep(10000);LONG64 all=0,sleeps=0;
 for(size_t i=1;i<LX_THREADS;i++){LONG64 now=InterlockedCompareExchange64(&sync_calls[i],0,0),z=InterlockedCompareExchange64(&sync_sleeps[i],0,0);
  all+=now-last[i];last[i]=now;sleeps+=z-slept[i];slept[i]=z;}
 char text[192];DWORD wrote;int n=snprintf(text,sizeof text,"lift image: %lld mutex and condition calls answered here (F6), %lld sleeps, in 10 s\n",(long long)all,(long long)sleeps);
 if(all)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);report_conds();}return 0;}
static void start_sync(void){if(getenv("PSXRS_LIFT_SYNC_HOST")||!getenv("PSXRS_X5_CONTINUE")||getenv("PSXRS_X5_IMPORT_TRACE")||getenv("PSXRS_THREAD_TRACE"))return;
 HMODULE synch=LoadLibraryA("api-ms-win-core-synch-l1-2-0.dll");if(!synch)return;sync_wait_on=(SyncWait)(void*)GetProcAddress(synch,"WaitOnAddress");
 sync_wake_one=(SyncWake)(void*)GetProcAddress(synch,"WakeByAddressSingle");sync_wake_all=(SyncWake)(void*)GetProcAddress(synch,"WakeByAddressAll");
 if(!sync_wait_on||!sync_wake_one||!sync_wake_all)return;
 for(size_t i=0;imports[i].slot;i++){if(imports[i].target<LX_HOST_BASE)continue;uint32_t x=(uint32_t)(imports[i].target-LX_HOST_BASE);
  if(strcmp(hosts[x].library,"libkernel")&&strcmp(hosts[x].library,"libScePosix"))continue;
  for(uint32_t n=0;n<LX_SYNC_NAMES&&sync_count<2*LX_SYNC_NAMES;n++){if(strcmp(imports[i].nid,sync_names[n].nid))continue;int seen=0;
   for(uint32_t k=0;k<sync_count;k++)seen|=sync_map[k].x==x;if(!seen){sync_map[sync_count].x=x;sync_map[sync_count].name=n;sync_count++;if(x<sync_low)sync_low=x;if(x>sync_high)sync_high=x;}}}
 if(sync_count&&getenv("PSXRS_LIFT_PROGRESS")){uintptr_t report=_beginthreadex(0,0,report_sync,0,0,0);if(report)CloseHandle((HANDLE)report);}}
"#
    };
}
