/* The yields' title (`yields.rs`): scePthreadYield and sched_yield answer 0 however many times
   they are called. */
typedef unsigned long u64;
#define KERNEL(nid) __asm__(nid "#K#K")
#define EXPORT __attribute__((visibility("default")))
EXPORT extern char library_kernel __asm__("libkernel");
char library_kernel;
u64 pthread_yield(void) KERNEL("T72hz6ffq08");
u64 posix_yield(void) KERNEL("6XG4B33N09g");
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define YIELDS 2000

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  for (u64 i = 0; i < YIELDS; i++) {
    CHECK(pthread_yield() == 0);
    CHECK(posix_yield() == 0);
  }
}
