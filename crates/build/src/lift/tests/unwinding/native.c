/* Runs the guest program on the host CPU, at the guest's own addresses, and prints what each case
   saw: `native.exe <case> <n> ...`. `guest.h` has the program's loaded parts and its entry. */
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>
#undef IN
#undef OUT
#include "host_state.h"
#include "guest.h"
enum { STACK = 0x100000 };

int main(int count, char **arguments) {
  uint8_t *base = VirtualAlloc((void *)GUEST_BASE, GUEST_SIZE, MEM_COMMIT | MEM_RESERVE,
                               PAGE_EXECUTE_READWRITE);
  /* Where the runner puts main's stack: the guest finds its thread's state by its stack. */
  uint8_t *stack = VirtualAlloc((void *)0x300000000ull, STACK, MEM_COMMIT | MEM_RESERVE,
                                PAGE_READWRITE);
  if ((uint64_t)(uintptr_t)base != GUEST_BASE || !stack) return 3;
  memcpy(base, guest_image, sizeof guest_image);
  FlushInstructionCache(GetCurrentProcess(), base, GUEST_SIZE);
  for (int i = 1; i + 1 < count; i += 2) {
    uint64_t *slot = (uint64_t *)(stack + STACK - 72);
    uint16_t control = 0x37f; uint32_t mxcsr = 0x1f80;
    memset(&host_in, 0, sizeof host_in);
    *slot = (uint64_t)(uintptr_t)host_exit;
    host_in.gpr[4] = (uint64_t)(uintptr_t)slot;
    host_in.gpr[7] = strtoull(arguments[i], 0, 0);
    host_in.gpr[6] = strtoull(arguments[i + 1], 0, 0);
    host_in.rflags = 0x202; host_in.mxcsr = mxcsr;
    memcpy(host_in.fx, &control, 2); memcpy(host_in.fx + 24, &mxcsr, 4);
    host_code = GUEST_ENTRY;
    host_run();
    printf("CASE %s %s %llx\n", arguments[i], arguments[i + 1],
           (unsigned long long)host_out.gpr[0]);
    fflush(stdout);
  }
  return 0;
}
