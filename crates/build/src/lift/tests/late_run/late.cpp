// The late module: its start and stop routines, and what the main program uses of it. Its
// exceptions are unwound by the unwinding test's `unwinder.c`, which is linked into it.
#include "guest.h"
#define NOINLINE __attribute__((noinline))

char library_kernel, library_late;
Seen late_seen = {0, 0, 0, 0, 7};
static __thread u64 counter = 41;
static __thread u64 zero;

extern "C" __attribute__((visibility("hidden"))) s32 late_start(u64 size, u64 argp, u64 third) {
  late_seen.starts++;
  late_seen.size = size;
  late_seen.argp = argp;
  late_seen.third = third;
  if (size == 666) __builtin_trap();
  return 5;
}
extern "C" __attribute__((visibility("hidden"))) s32 late_stop(u64 size, s32 *argp, u64 third) {
  *argp = third ? -1 : (s32)size + (s32)late_seen.starts;
  return 9;
}

s32 late_add(s32 left, s32 right) { return left + right; }
u64 late_tls(void) {
  if (zero) return 0;
  return ++counter;
}

static volatile s32 cleaned;
struct Guard { ~Guard() { cleaned = cleaned + 10; } };
static NOINLINE void inner(s32 value) {
  if (value) throw value;
  cleaned = 1000;
}
static NOINLINE void middle(s32 value) {
  Guard guard;
  inner(value);
  cleaned = 2000;
}
s32 late_throw(s32 value) {
  cleaned = 0;
  try {
    middle(value);
  } catch (int caught) {
    return cleaned + caught;
  }
  return -1;
}
