/* Full host lifecycle fixture. Main observes the worker holding the mutex before taking it:
   it can acquire it only after cond_wait has released it inside the host. */
typedef unsigned long u64;
typedef int s32;
#define KERNEL(nid) __asm__(nid "#K#K")
__attribute__((visibility("default"))) extern char library_kernel __asm__("libkernel");
char library_kernel;
s32 mutex_init(u64 *, const void *, const char *) KERNEL("cmo1RIYva9o");
s32 mutex_lock(u64 *) KERNEL("9UK1vLZQft4");
s32 mutex_unlock(u64 *) KERNEL("tn3VlD0hG60");
s32 cond_wait(u64 *, u64 *) KERNEL("WKAXJ4XBPQ4");
s32 once(u64 *, void (*)(void)) KERNEL("14bOACANTBo");
s32 thread_create(u64 *, void *, u64 (*)(void *), void *, const char *) KERNEL("6UgtwV+0zb4");
s32 file_open(const char *, s32, s32) KERNEL("1G3lF1Gg1k8");
long file_read(s32, void *, u64) KERNEL("Cg4srZ6TKbU");
s32 missing(void) KERNEL("SLOTmissing");
s32 yield(void) KERNEL("T72hz6ffq08");
s32 sleep_seconds(unsigned) KERNEL("-ZR+hG7aDHw");
s32 usleep(unsigned) KERNEL("1jfXLRVzisc");
#define CHECK(c) do { if (!(c)) __builtin_trap(); } while (0)
static u64 mutex, condition, first_once, second_once;
static volatile s32 entered, called;
static char mode;
static void inner(void) { CHECK(yield() == 0); called = 1; }
static void outer(void) { CHECK(once(&second_once, inner) == 0); }
static u64 waiter(void *unused) {
  if (mode >= '4') { entered = 1; CHECK(sleep_seconds(60) == 0); return 0; }
  CHECK(mutex_lock(&mutex) == 0);
  entered = 1;
  CHECK(cond_wait(&condition, &mutex) == 0);
  return (u64)unused;
}
__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  char which = 0;
  s32 file = file_open("/app0/case.txt", 0, 0);
  CHECK(file >= 0 && file_read(file, &which, 1) == 1);
  mode = which;
  CHECK(once(&first_once, outer) == 0 && called == 1);
  CHECK(mutex_init(&mutex, 0, "lifecycle") == 0);
  u64 thread = 0;
  CHECK(thread_create(&thread, 0, waiter, 0, "waiter") == 0);
  while (!entered) CHECK(yield() == 0);
  if (which < '4') CHECK(mutex_lock(&mutex) == 0);
  else CHECK(usleep(100000) == 0);
  if (which == '2' || which == '5') missing();
  if (which == '3' || which == '6') *(volatile u64 *)0x3ffffff000ul = 1;
  /* case 1 exits with the worker inside a real host condition wait. */
}
