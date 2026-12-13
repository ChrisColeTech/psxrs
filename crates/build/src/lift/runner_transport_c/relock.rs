//! Windows F6 diagnostics. Like the host mutex, distinguish a second unlock after
//! an ignored EDEADLK. Require a witnessed successful release in between. Neither
//! the ownership word nor any answer to the guest depends on this history.

macro_rules! relock {
    () => {
        r#"typedef struct{uint64_t id,m,lock,release;LONG epoch;}Relock;
static _Thread_local Relock relock;
/* Destroy invalidates pending pairs even on another thread. A hash collision or
   nested relock can only lose the hint (the ordinary diagnostic then wins). */
static volatile LONG epochs[LX_THREADS];
static volatile LONG*epoch_of(uint64_t m){return &epochs[(m>>7)%LX_THREADS];}
static volatile LONG sync_unpaired,sync_paired;
static void report_relocks(void){
 if(!sync_paired&&!sync_unpaired)return;
 char text[160];DWORD wrote;
 int n=snprintf(text,sizeof text,"lift image: F6 totals: paired %ld unpaired %ld (EDEADLK, release 0, EPERM; unpaired EPERM)\n",
  sync_paired,sync_unpaired);
 WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
static void sync_refused(uint64_t id,uint64_t m,uint64_t word,uint64_t caller,uint64_t lock,uint64_t release){
 LONG count=InterlockedIncrement(lock?&sync_paired:&sync_unpaired);
 if(count>32&&(count&(count-1)))return;
 char text[320];DWORD wrote;
 int n=snprintf(text,sizeof text,"lift image: %s (F6): thread %llu mutex %llx word %llx caller %llx count %ld",
  lock?"mutex relock sequence":"mutex unlock refused 80020001 by the image",
  (unsigned long long)id,(unsigned long long)m,(unsigned long long)word,(unsigned long long)caller,count);
 if(lock)n+=snprintf(text+n,sizeof text-n,": EDEADLK at %llx, released at %llx, EPERM at %llx",
  (unsigned long long)lock,(unsigned long long)release,(unsigned long long)caller);
 text[n++]='\n';WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
static void note_unlock(Cpu*c,uint64_t id,uint64_t m,uint64_t result,uint64_t word){
 int match=relock.m==m&&relock.id==id&&relock.epoch==*epoch_of(m);
 if(!result){if(match)relock.release=sync_caller(c);return;}
 uint64_t lock=match&&relock.release?relock.lock:0;
 if(match)relock.m=0;
 sync_refused(id,m,word,sync_caller(c),lock,relock.release);}
"#
    };
}
