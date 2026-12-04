/* The condition races' title (`cond_races.rs`, F6): one case per lost-wakeup class, each many
   rounds, checked exactly. A missed wakeup hangs a round and the harness's watchdog fails it.
   1 ping-pong: two threads hand a turn back and forth, so every signal lands near a wait's start.
   2 broadcast: every one of six waiters wakes on each generation.
   3 timeout race: tiny timed waits race the signal; each returns 0 or ETIMEDOUT with the mutex
     held again, and the waiter ends once the flag is set.
   4 contended retake: waiters woken by broadcast retake a mutex two hammers keep busy. */
typedef unsigned long u64;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_kernel __asm__("libkernel");
char library_kernel;
s32 mutex_init(u64 *, u64 *, const char *) KERNEL("cmo1RIYva9o");
s32 mutex_lock(u64 *) KERNEL("9UK1vLZQft4");
s32 mutex_trylock(u64 *) KERNEL("upoVrzMHFeE");
s32 mutex_unlock(u64 *) KERNEL("tn3VlD0hG60");
s32 cond_init(u64 *, u64 *, const char *) KERNEL("2Tb92quprl0");
s32 cond_wait(u64 *, u64 *) KERNEL("WKAXJ4XBPQ4");
s32 cond_timedwait(u64 *, u64 *, u64) KERNEL("BmMjYxmew1w");
s32 cond_signal(u64 *) KERNEL("kDh-NfxgMtE");
s32 cond_broadcast(u64 *) KERNEL("JGgj7Uvrl+A");
s32 thread_create(u64 *, void *, u64 (*)(void *), void *, const char *) KERNEL("6UgtwV+0zb4");
s32 thread_join(u64, u64 *) KERNEL("onNY9Byn-W8");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define BUSY 0x80020010
#define TIMED_OUT 0x8002003c
#define TURNS 20000
#define GENERATIONS 2000
#define WAITERS 6
#define RACES 2000

static u64 lock, turned, wide;
static volatile u64 turn, generation, woken, flag, stop, hammered;

/* The caller holds the default (errorcheck) mutex: its own trylock is BUSY. */
static void held(void) { CHECK(mutex_trylock(&lock) == BUSY); }

static u64 pong(void *unused) {
  for (u64 i = 0; i < TURNS; i++) {
    CHECK(mutex_lock(&lock) == 0);
    while (turn != 1)
      CHECK(cond_wait(&turned, &lock) == 0);
    turn = 0;
    CHECK(cond_signal(&turned) == 0);
    CHECK(mutex_unlock(&lock) == 0);
  }
  return (u64)unused;
}

static u64 waiter(void *unused) {
  u64 seen = 0;
  for (;;) {
    CHECK(mutex_lock(&lock) == 0);
    while (generation == seen && !stop)
      CHECK(cond_wait(&wide, &lock) == 0);
    held();
    if (stop && generation == seen) {
      CHECK(mutex_unlock(&lock) == 0);
      return (u64)unused;
    }
    seen = generation;
    woken++;
    CHECK(cond_signal(&turned) == 0);
    CHECK(mutex_unlock(&lock) == 0);
  }
}

static u64 hammer(void *unused) {
  while (!stop) {
    CHECK(mutex_lock(&lock) == 0);
    hammered++;
    CHECK(mutex_unlock(&lock) == 0);
  }
  return (u64)unused;
}

static u64 racer(void *unused) {
  for (u64 i = 0; i < RACES; i++) {
    CHECK(mutex_lock(&lock) == 0);
    while (flag != 1) {
      /* 100 to 499 us: near a wake-up's own latency, so timeouts and signals cross. Shorter
         ones let the racer starve main of the mutex under os's (unfair) host implementation:
         it retakes the mutex the moment its time is out, ahead of a waiting locker. */
      s32 result = cond_timedwait(&turned, &lock, 100 + i % 400);
      CHECK(result == 0 || result == TIMED_OUT);
      held();
    }
    flag = 0;
    CHECK(mutex_unlock(&lock) == 0);
  }
  return (u64)unused;
}

static void start_thread(u64 *thread, u64 (*entry)(void *)) {
  CHECK(thread_create(thread, 0, entry, 0, "case") == 0);
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  CHECK(mutex_init(&lock, 0, "lock") == 0);
  CHECK(cond_init(&turned, 0, "turned") == 0);
  CHECK(cond_init(&wide, 0, "wide") == 0);
  u64 one = 0, result = 0, waiters[WAITERS], hammers[2];
  /* 1: ping-pong. */
  start_thread(&one, pong);
  for (u64 i = 0; i < TURNS; i++) {
    CHECK(mutex_lock(&lock) == 0);
    turn = 1;
    CHECK(cond_signal(&turned) == 0);
    while (turn != 0)
      CHECK(cond_wait(&turned, &lock) == 0);
    CHECK(mutex_unlock(&lock) == 0);
  }
  CHECK(thread_join(one, &result) == 0);
  /* 2 and 4: broadcast generations to six waiters while two threads hammer the mutex. */
  for (int i = 0; i < WAITERS; i++)
    start_thread(&waiters[i], waiter);
  for (int i = 0; i < 2; i++)
    start_thread(&hammers[i], hammer);
  for (u64 g = 1; g <= GENERATIONS; g++) {
    CHECK(mutex_lock(&lock) == 0);
    generation = g;
    CHECK(cond_broadcast(&wide) == 0);
    while (woken != g * WAITERS)
      CHECK(cond_wait(&turned, &lock) == 0);
    CHECK(mutex_unlock(&lock) == 0);
  }
  CHECK(mutex_lock(&lock) == 0);
  stop = 1;
  CHECK(cond_broadcast(&wide) == 0);
  CHECK(mutex_unlock(&lock) == 0);
  for (int i = 0; i < WAITERS; i++)
    CHECK(thread_join(waiters[i], &result) == 0);
  for (int i = 0; i < 2; i++)
    CHECK(thread_join(hammers[i], &result) == 0);
  CHECK(woken == GENERATIONS * WAITERS && hammered > 0);
  /* 3: timeouts race the signal. */
  start_thread(&one, racer);
  for (u64 i = 0; i < RACES; i++) {
    CHECK(mutex_lock(&lock) == 0);
    flag = 1;
    CHECK(cond_signal(&turned) == 0);
    CHECK(mutex_unlock(&lock) == 0);
    for (;;) {
      CHECK(mutex_lock(&lock) == 0);
      u64 taken = flag == 0;
      CHECK(mutex_unlock(&lock) == 0);
      if (taken)
        break;
    }
  }
  CHECK(thread_join(one, &result) == 0);
}
