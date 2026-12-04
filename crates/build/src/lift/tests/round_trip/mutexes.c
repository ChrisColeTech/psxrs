/* The mutex protocol's title (`mutexes.rs`): every rule of os's mutex HLE checked from the guest,
   so that the same title passes with the host answering every call and with the image answering
   the uncontended ones. A failed check traps, and the run fails. */
typedef unsigned long u64;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_kernel __asm__("libkernel");
char library_kernel;
s32 mutex_init(u64 *, u64 *, const char *) KERNEL("cmo1RIYva9o");
s32 mutex_lock(u64 *) KERNEL("9UK1vLZQft4");
s32 mutex_trylock(u64 *) KERNEL("upoVrzMHFeE");
s32 mutex_timedlock(u64 *, unsigned) KERNEL("IafI2PxcPnQ");
s32 mutex_unlock(u64 *) KERNEL("tn3VlD0hG60");
s32 mutex_destroy(u64 *) KERNEL("2Of0f+3mhhE");
s32 posix_lock(u64 *) KERNEL("7H0iTOciTLo");
s32 posix_unlock(u64 *) KERNEL("2Z+PpY6CaJg");
s32 attr_init(u64 *) KERNEL("F8bUHwAG284");
s32 attr_settype(u64 *, s32) KERNEL("iMp8QpE+XO4");
s32 cond_init(u64 *, u64 *, const char *) KERNEL("2Tb92quprl0");
s32 cond_wait(u64 *, u64 *) KERNEL("WKAXJ4XBPQ4");
s32 cond_signal(u64 *) KERNEL("kDh-NfxgMtE");
s32 thread_create(u64 *, void *, u64 (*)(void *), void *, const char *) KERNEL("6UgtwV+0zb4");
s32 thread_join(u64, u64 *) KERNEL("onNY9Byn-W8");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define INVALID 0x80020016
#define NOT_PERMITTED 0x80020001
#define BUSY 0x80020010
#define DEADLOCK 0x8002000b
#define TIMED_OUT 0x8002003c
#define ROUNDS 2000
#define ALONE 10000

static u64 shared, counter, cond;
static volatile u64 flag, probed;

static u64 make(s32 type) {
  u64 attr = 0, mutex = 0;
  CHECK(attr_init(&attr) == 0);
  CHECK(attr_settype(&attr, type) == 0);
  CHECK(mutex_init(&mutex, &attr, "m") == 0);
  return mutex;
}

/* Another thread: it may not unlock what main holds and cannot take it in time; once main waits
   on the condition it takes the mutex, wakes main, and both count at once. */
static u64 other(void *unused) {
  CHECK(mutex_unlock(&shared) == NOT_PERMITTED);
  CHECK(mutex_trylock(&shared) == BUSY);
  CHECK(mutex_timedlock(&shared, 2000) == TIMED_OUT);
  probed = 1;
  CHECK(mutex_lock(&shared) == 0);
  flag = 1;
  CHECK(cond_signal(&cond) == 0);
  CHECK(mutex_unlock(&shared) == 0);
  for (int i = 0; i < ROUNDS; i++) {
    CHECK(mutex_lock(&shared) == 0);
    counter++;
    CHECK(mutex_unlock(&shared) == 0);
  }
  return (u64)unused;
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  /* Error-checking (the default): no relock, no second unlock; the POSIX name answers errno. */
  u64 checked = 0;
  CHECK(mutex_init(&checked, 0, "checked") == 0);
  CHECK(mutex_lock(&checked) == 0);
  CHECK(mutex_lock(&checked) == DEADLOCK);
  CHECK(posix_lock(&checked) == 11);
  CHECK(mutex_trylock(&checked) == BUSY);
  CHECK(mutex_unlock(&checked) == 0);
  CHECK(mutex_unlock(&checked) == NOT_PERMITTED);
  CHECK(posix_unlock(&checked) == 1);
  /* Recursive: taken again, given back as often. */
  u64 recursive = make(2);
  for (int i = 0; i < 3; i++)
    CHECK(mutex_lock(&recursive) == 0);
  CHECK(mutex_trylock(&recursive) == 0);
  for (int i = 0; i < 4; i++)
    CHECK(mutex_unlock(&recursive) == 0);
  CHECK(mutex_unlock(&recursive) == NOT_PERMITTED);
  /* Normal: a trylock by the owner is busy. */
  u64 normal = make(3);
  CHECK(mutex_lock(&normal) == 0);
  CHECK(mutex_trylock(&normal) == BUSY);
  CHECK(mutex_unlock(&normal) == 0);
  /* The static initializer becomes a mutex on first lock. */
  u64 initial = 0;
  CHECK(mutex_lock(&initial) == 0);
  CHECK(initial > 2);
  CHECK(mutex_unlock(&initial) == 0);
  /* One thread alone: the uncontended calls the image takes off the transport. */
  for (int i = 0; i < ALONE; i++) {
    CHECK(mutex_lock(&initial) == 0);
    CHECK(mutex_unlock(&initial) == 0);
  }
  /* Destroy: refused while held; a destroyed mutex is invalid. */
  CHECK(mutex_lock(&normal) == 0);
  CHECK(mutex_destroy(&normal) == BUSY);
  CHECK(mutex_unlock(&normal) == 0);
  CHECK(mutex_destroy(&normal) == 0);
  CHECK(mutex_lock(&normal) == INVALID);
  /* Contention and a condition wait that releases the mutex. */
  CHECK(mutex_init(&shared, 0, "shared") == 0);
  CHECK(cond_init(&cond, 0, "cond") == 0);
  CHECK(mutex_lock(&shared) == 0);
  u64 thread = 0, result = 0;
  CHECK(thread_create(&thread, 0, other, 0, "other") == 0);
  /* The other thread's checks run while main holds it; then main waits for its signal. */
  while (!probed)
    ;
  while (!flag)
    CHECK(cond_wait(&cond, &shared) == 0);
  CHECK(mutex_trylock(&shared) == BUSY);
  CHECK(mutex_unlock(&shared) == 0);
  for (int i = 0; i < ROUNDS; i++) {
    CHECK(mutex_lock(&shared) == 0);
    counter++;
    CHECK(mutex_unlock(&shared) == 0);
  }
  CHECK(thread_join(thread, &result) == 0);
  CHECK(counter == 2 * ROUNDS);
  CHECK(mutex_destroy(&shared) == 0);
}
