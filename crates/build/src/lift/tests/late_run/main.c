/* The main program. `/app0/case.txt` says what it does. A check that fails traps, which ends the
   run with a failure, and a case that should have stopped earlier returns from `start`, which
   ends it without one. */
#include "guest.h"
s32 load_start(const char *, u64, const void *, unsigned, const void *, s32 *) KERNEL("wzvqT4UqKX8");
s32 stop_unload(s32, u64, void *, unsigned, const void *, s32 *) KERNEL("QKd0qM58Qes");
s32 find_symbol(s32, const char *, void **) KERNEL("LwG8g3niqwA");
s32 module_at(u64, s32, void *) KERNEL("f7KBOafysXo");
s32 unwind_at(u64, s32, void *) KERNEL("RpQJJVKTiFM");
s32 thread_create(u64 *, void *, u64 (*)(void *), void *, const char *) KERNEL("6UgtwV+0zb4");
s32 thread_join(u64, u64 *) KERNEL("onNY9Byn-W8");
s32 file_open(const char *, s32, s32) KERNEL("1G3lF1Gg1k8");
long file_read(s32, void *, u64) KERNEL("Cg4srZ6TKbU");

char library_kernel, library_late;
static const char path[] = "/app0/Media/late.prx";
static volatile s32 loaded;
static u64 information[64];
#define CHECK(condition) do { if (!(condition)) __builtin_trap(); } while (0)
#define NO_SUCH ((s32)0x80020003)

/* It started before the load, and uses the module's TLS after it. */
static u64 other_thread(void *argument) {
  while (!loaded) __asm__ volatile("pause");
  u64 first = late_tls();
  return first * 100 + late_tls() + (u64)argument;
}

static void whole_life(void) {
  u64 thread = 0, other = 0, argument = 3, (*tls)(void) = 0;
  s32 result = -1, stopped = 0, (*add)(s32, s32) = 0;
  CHECK(find_symbol(1, "puts", (void **)&add) == NO_SUCH && !add);
  CHECK(thread_create(&thread, 0, other_thread, (void *)10000, "other") == 0);

  s32 handle = load_start(path, sizeof argument, &argument, 0, 0, &result);
  CHECK(handle > 0 && result == 5);
  CHECK(late_seen.starts == 1 && late_seen.size == sizeof argument);
  CHECK(late_seen.argp == (u64)&argument && late_seen.third == 0);
  CHECK(late_seen.constructed == 7);
  CHECK(late_add(20, 22) == 42);
  CHECK(find_symbol(handle, "puts", (void **)&add) == 0 && add(30, 5) == 35);
  CHECK(add == late_add); /* the slot and the lookup give one address */
  tls = late_tls;
  CHECK(tls() == 42 && late_tls() == 43);
  loaded = 1;
  CHECK(thread_join(thread, &other) == 0 && other == 10000 + 4200 + 43);
  CHECK(late_tls() == 44);

  CHECK(module_at((u64)add, 0, information) == 0);
  information[0] = 0x130;
  CHECK(unwind_at((u64)add, 0, information) == 0 && information[0x108 / 8]);
  CHECK(late_throw(5) == 15 && late_throw(6) == 16 && late_throw(0) == -1);

  CHECK(load_start(path, 0, 0, 0, 0, 0) == handle && late_seen.starts == 1);
  CHECK(stop_unload(handle, 0, 0, 0, 0, 0) == 0);
  CHECK(module_at((u64)add, 0, information) == 0 && !stopped);
  CHECK(stop_unload(handle, 20, &stopped, 0, 0, &result) == 0);
  CHECK(stopped == 21 && result == 9);
  CHECK(module_at((u64)add, 0, information) == NO_SUCH);
  CHECK(find_symbol(handle, "puts", (void **)&add) == NO_SUCH);
}

__attribute__((force_align_arg_pointer, visibility("hidden"))) void start(void) {
  char which = 0;
  s32 file = file_open("/app0/case.txt", 0, 0);
  CHECK(file >= 0 && file_read(file, &which, 1) == 1);
  switch (which) {
  case '1': whole_life(); return;
  case '2': late_add(1, 2); return;
  case '3': /* a title that goes on after a load that failed */
    CHECK(load_start("/app0/Media/none.prx", 0, 0, 0, 0, 0) == (s32)0x80020002);
    late_add(1, 2);
    return;
  case '4': information[0] = late_seen.constructed; return;
  case '5': whole_life(); late_add(1, 2); return;
  case '6': load_start(path, 666, 0, 0, 0, 0); return; /* its start halts */
  }
  __builtin_trap();
}
