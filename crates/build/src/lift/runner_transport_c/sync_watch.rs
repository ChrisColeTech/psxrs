//! What the image's condition waits wait for (`sync.rs`), for a run with `PSXRS_LIFT_PROGRESS`:
//! every 10 s, the conditions waited on most, each with the guest's call site, how many of its
//! waits timed out and after how long, and how many signals that condition got. A wait that
//! always times out at a fixed time is one whose signal is not coming (GTA VI's render thread
//! in a load). A macro, so that its text is part of the one transport constant; it comes before
//! `sync`.

macro_rules! sync_watch {
    () => {
        r#"#define LX_WATCH_CONDS 64
typedef struct{volatile LONG64 key;uint64_t cv,caller,timeout;volatile LONG64 waits,timeouts,seen_waits,seen_timeouts;}CondWatch;
typedef struct{volatile LONG64 cv,signals,seen;}CondSignals;
static CondWatch cond_watch[LX_WATCH_CONDS];static CondSignals cond_signals[LX_WATCH_CONDS];
/* The entry for `key` (never 0), made if there is room; 0 when the table is full. */
static size_t watch_slot(volatile LONG64*keys,size_t stride,LONG64 key){for(size_t n=0;n<LX_WATCH_CONDS;n++){size_t i=((size_t)key*2654435761u+n)%LX_WATCH_CONDS;
 volatile LONG64*k=(volatile LONG64*)((char*)keys+i*stride);LONG64 was=InterlockedCompareExchange64(k,key,0);if(!was||was==key)return i+1;}return 0;}
/* A wait on `cv` from guest `caller`; `timeout` microseconds (UINT64_MAX: none); `timed_out`. */
static void watch_wait(uint64_t cv,uint64_t caller,uint64_t timeout,int timed_out){LONG64 key=(LONG64)((cv^(caller<<20))|1);
 size_t i=watch_slot(&cond_watch[0].key,sizeof(CondWatch),key);if(!i)return;CondWatch*w=&cond_watch[i-1];w->cv=cv;w->caller=caller;w->timeout=timeout;
 InterlockedIncrement64(&w->waits);if(timed_out)InterlockedIncrement64(&w->timeouts);}
static void watch_signal(uint64_t cv){size_t i=watch_slot(&cond_signals[0].cv,sizeof(CondSignals),(LONG64)cv);if(i)InterlockedIncrement64(&cond_signals[i-1].signals);}
/* The guest's return address of the import being answered: the word at its stack pointer. */
static uint64_t sync_caller(Cpu*c){uint64_t s=c->gpr[4];return s&&!(s&7)&&s<=LX_GUEST_SIZE-8?*(volatile uint64_t*)(guest_base+s):0;}
static LONG64 signals_since(uint64_t cv){for(size_t i=0;i<LX_WATCH_CONDS;i++)if((uint64_t)cond_signals[i].cv==cv){LONG64 now=cond_signals[i].signals;return now-cond_signals[i].seen;}return 0;}
/* The six conditions waited on most in the last 10 s. */
static void report_conds(void){size_t shown[6];size_t count=0;LONG64 most[6];
 for(size_t i=0;i<LX_WATCH_CONDS;i++){CondWatch*w=&cond_watch[i];LONG64 n=w->waits-w->seen_waits;if(!w->key||n<=0)continue;
  size_t at;if(count<6)at=count++;else if(n>most[5])at=5;else continue;while(at>0&&most[at-1]<n){most[at]=most[at-1];shown[at]=shown[at-1];at--;}most[at]=n;shown[at]=i;}
 for(size_t k=0;k<count;k++){CondWatch*w=&cond_watch[shown[k]];LONG64 waits=w->waits-w->seen_waits,outs=w->timeouts-w->seen_timeouts;char text[256];DWORD wrote;
  int n=snprintf(text,sizeof text,"lift image: condition %llx from %llx: %lld waits, %lld timed out (timeout %llu us), %lld signals\n",(unsigned long long)w->cv,(unsigned long long)w->caller,
   (long long)waits,(long long)outs,(unsigned long long)w->timeout,(long long)signals_since(w->cv));WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
 for(size_t i=0;i<LX_WATCH_CONDS;i++){cond_watch[i].seen_waits=cond_watch[i].waits;cond_watch[i].seen_timeouts=cond_watch[i].timeouts;cond_signals[i].seen=cond_signals[i].signals;}}
"#
    };
}
