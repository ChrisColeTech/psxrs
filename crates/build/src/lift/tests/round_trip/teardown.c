/* The teardown title (`teardown.rs`, G43): main ends while six threads wait in the host (a
   condition wait no one signals) and two make host calls without pause, so the run's end meets
   threads in every state a title's pool can be in. */
typedef unsigned long u64;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_kernel __asm__("libkernel");
char library_kernel;
s32 mutex_init(u64 *, u64 *, const char *) KERNEL("cmo1RIYva9o");
s32 mutex_lock(u64 *) KERNEL("9UK1vLZQft4");
s32 cond_init(u64 *, u64 *, const char *) KERNEL("2Tb92quprl0");
s32 cond_wait(u64 *, u64 *) KERNEL("WKAXJ4XBPQ4");
s32 yield(void) KERNEL("T72hz6ffq08");
s32 thread_create(u64 *, void *, u64 (*)(void *), void *, const char *) KERNEL("6UgtwV+0zb4");
s32 usleep(unsigned) KERNEL("1jfXLRVzisc");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define WAITERS 6
#define SPINNERS 2

static u64 mutex, cond;
static volatile u64 waiting;

static u64 waiter(void *unused) {
  CHECK(mutex_lock(&mutex) == 0);
  __atomic_add_fetch(&waiting, 1, __ATOMIC_SEQ_CST);
  for (;;)
    cond_wait(&cond, &mutex);
  return (u64)unused;
}

static u64 spinner(void *unused) {
  for (;;)
    yield();
  return (u64)unused;
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  CHECK(mutex_init(&mutex, 0, "teardown") == 0);
  CHECK(cond_init(&cond, 0, "teardown") == 0);
  u64 thread = 0;
  for (int i = 0; i < WAITERS; i++)
    CHECK(thread_create(&thread, 0, waiter, 0, "waiter") == 0);
  for (int i = 0; i < SPINNERS; i++)
    CHECK(thread_create(&thread, 0, spinner, 0, "spinner") == 0);
  while (waiting < WAITERS)
    usleep(100);
  usleep(1000);
}
