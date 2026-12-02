/* The round-trip benchmark's title (`mod.rs`): main locks and unlocks one mutex CALLS times, and
   with `/app0/case.txt` 2 a second thread yield-spins meanwhile, as Neptunia's thread 104 does.
   Every call carries two stamps of the time-stamp counter in registers its function doesn't
   read: rsi just before the call, rdx just after the thread's previous call returned. */
typedef unsigned long u64;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_kernel __asm__("libkernel");
char library_kernel;
s32 mutex_init(u64 *, const void *, const char *) KERNEL("cmo1RIYva9o");
s32 mutex_lock(u64 *, u64, u64) KERNEL("9UK1vLZQft4");
s32 mutex_unlock(u64 *, u64, u64) KERNEL("tn3VlD0hG60");
s32 yield(u64, u64) KERNEL("T72hz6ffq08");
s32 thread_create(u64 *, void *, u64 (*)(void *), void *, const char *) KERNEL("6UgtwV+0zb4");
s32 thread_join(u64, u64 *) KERNEL("onNY9Byn-W8");
s32 file_open(const char *, s32, s32) KERNEL("1G3lF1Gg1k8");
long file_read(s32, void *, u64) KERNEL("Cg4srZ6TKbU");
s32 usleep(unsigned) KERNEL("1jfXLRVzisc");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define CALLS 3000

static volatile s32 stop;

static inline u64 stamp(void) {
  unsigned low, high;
  __asm__ volatile("rdtsc" : "=a"(low), "=d"(high));
  return ((u64)high << 32) | low;
}

static u64 spinner(void *unused) {
  u64 after = 0;
  while (!stop) {
    u64 before = stamp();
    yield(before, after);
    after = stamp();
  }
  return (u64)unused;
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  char which = 0;
  s32 file = file_open("/app0/case.txt", 0, 0);
  CHECK(file >= 0 && file_read(file, &which, 1) == 1);
  u64 mutex = 0, thread = 0, result = 0, after = 0;
  CHECK(mutex_init(&mutex, 0, "bench") == 0);
  if (which == '2')
    CHECK(thread_create(&thread, 0, spinner, 0, "spinner") == 0);
  for (int i = 0; i < CALLS; i++) {
    u64 before = stamp();
    CHECK(mutex_lock(&mutex, before, after) == 0);
    after = stamp();
    before = stamp();
    CHECK(mutex_unlock(&mutex, before, after) == 0);
    after = stamp();
  }
  if (which == '2') {
    stop = 1;
    CHECK(thread_join(thread, &result) == 0);
  }
}
