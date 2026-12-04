/* Runs one loop of stack_growth/cases.rs on the host CPU and as lifted C, from the same state, for
   more and more rounds. It prints the host stack the lifted loop used, and stops by itself when
   that passes BOUND, long before the stack runs out. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <stdlib.h>
#include <windows.h>
#include "host_state.h"

typedef struct Code { uint64_t address; void (*lifted)(Cpu *); int length; uint8_t bytes[64]; } Code;
typedef struct Case { const char *name; uint64_t entry, a, b; } Case;
#include "stack_cases.h" /* codes[], cases[], LEAF and BOUND */

/* The host's own control: round down, every exception masked, and one old exception flag. */
enum { WINDOW = 1024, FLAGS = 0xcd5, HOST_MXCSR = 0x3fa0 };
static _Alignas(64) uint8_t memory[WINDOW], host_memory[WINDOW];
static uintptr_t top, low;
static uint64_t dispatches, wrong_host;
/* The guest's control bits, which stay loaded between its functions (LIFT-SPEED item 3). */
static uint32_t guest_control;

static __attribute__((noinline)) void measure(void) {
  uintptr_t here = (uintptr_t)__builtin_frame_address(0);
  if (here < low) low = here;
  dispatches++;
  if ((_mm_getcsr() & ~0x3fu) != guest_control) wrong_host++;
  if (top - low > BOUND) {
    printf("GREW past %d bytes after %llu dispatches\n", BOUND, (unsigned long long)dispatches);
    fflush(stdout);
    _exit(3);
  }
}
void lx_dispatch(Cpu *c) {
  measure();
  for (size_t i = 0; i < sizeof codes / sizeof *codes; i++)
    if (codes[i].address == c->rip) LX_TAIL return codes[i].lifted(c);
  lx_unsupported(c, c->rip, 6);
}

/* Every call here returns normally. */
int lx_return(Cpu *c, uint64_t slot, uint64_t back, uint64_t site) {
  (void)slot; (void)back; lx_unsupported(c, site, 8); return 1;
}

static void start(const Case *k, uint64_t rounds, uint32_t mxcsr) {
  uint64_t back = (uint64_t)(uintptr_t)host_exit;
  uint16_t control = 0x37f;
  memset(&host_in, 0, sizeof host_in); memset(memory, 0, sizeof memory);
  memcpy(memory + 512, &back, 8); memcpy(memory + 72, &k->a, 8);
  host_in.gpr[0] = k->b; host_in.gpr[1] = rounds; host_in.gpr[2] = LEAF; host_in.gpr[3] = k->a;
  host_in.gpr[4] = (uint64_t)(uintptr_t)(memory + 512);
  host_in.gpr[7] = (uint64_t)(uintptr_t)(memory + 64);
  host_in.rflags = 0x202; host_in.mxcsr = mxcsr;
  for (int lane = 0; lane < 8; lane++) { /* the last lane is denormal all along */
    float x = 0.1f + (float)lane, y = lane == 7 ? 1e-40f : 0.7f, z = lane == 7 ? 1e-41f : 0.3f;
    if (lane == 7 || lane == 3) x = 2e-40f;
    if (lane == 3) y = 1e-45f;
    memcpy(host_in.ymm[0] + lane * 4, &x, 4); memcpy(host_in.ymm[1] + lane * 4, &y, 4);
    memcpy(host_in.ymm[2] + lane * 4, &z, 4);
  }
  for (int i = 0; i < 24; i++) { /* from rdi+32 to rdi+128 */
    float v = 0.25f + (float)i * 0.01f;
    memcpy(memory + 96 + i * 4, &v, 4);
  }
  memcpy(host_in.fx, &control, 2); memcpy(host_in.fx + 24, &mxcsr, 4);
}

/* Whether the two ended in the same state, with the host's MXCSR as it was. */
static int same(const Cpu *c, uint32_t after) {
  if (c->halted || wrong_host || after != HOST_MXCSR || c->rip != (uint64_t)(uintptr_t)host_exit)
    return 0;
  return !memcmp(memory, host_memory, WINDOW) && !memcmp(c->gpr, host_out.gpr, sizeof c->gpr) &&
         !memcmp(c->ymm, host_out.ymm, sizeof c->ymm) && c->mxcsr == host_out.mxcsr &&
         !((c->rflags ^ host_out.rflags) & FLAGS);
}

int main(int count, char **arguments) {
  const Case *k = &cases[count > 1 ? atoi(arguments[1]) : 0];
  const uint32_t controls[] = {0x1f80, 0xffc0}; /* 0xffc0: toward zero, with FTZ and DAZ */
  int wrong = 0;
  size_t size = LEAF + 0x1000 - codes[0].address;
  uint64_t base = codes[0].address & ~0xffffull;
  if (!VirtualAlloc((void *)base, size + 0x10000, MEM_COMMIT | MEM_RESERVE,
                    PAGE_EXECUTE_READWRITE)) return 2;
  for (size_t i = 0; i < sizeof codes / sizeof *codes; i++)
    memcpy((void *)(uintptr_t)codes[i].address, codes[i].bytes, codes[i].length);
  FlushInstructionCache(GetCurrentProcess(), (void *)base, size);
  for (int i = 0; i < 2; i++)
    for (uint64_t rounds = 10; rounds <= 1000000; rounds *= rounds == 10 ? 100 : 1000) {
      static Cpu c;
      uint32_t own = _mm_getcsr(), after;
      start(k, rounds, controls[i]);
      host_code = k->entry;
      host_run();
      memcpy(host_memory, memory, WINDOW);
      start(k, rounds, controls[i]);
      memset(&c, 0, sizeof c);
      memcpy(c.gpr, host_in.gpr, sizeof c.gpr); memcpy(c.ymm, host_in.ymm, sizeof c.ymm);
      c.rip = k->entry; c.rflags = host_in.rflags; c.mxcsr = controls[i]; c.memory_size = ~0ull;
      c.x87.control = 0x37f; c.x87.tag = 0xffff;
      dispatches = wrong_host = 0;
      low = top = (uintptr_t)__builtin_frame_address(0);
      guest_control = (controls[i] | 0x1f80u) & ~0x3fu;
      _mm_setcsr(HOST_MXCSR);
      lx_guest_call(&c, lx_dispatch);
      after = _mm_getcsr();
      _mm_setcsr(own);
      int ok = same(&c, after) && dispatches >= rounds * 2 - 1;
      wrong += !ok;
      printf("rounds=%llu stack=%llu %s\n", (unsigned long long)rounds,
             (unsigned long long)(top - low), ok ? "same" : "WRONG");
      if (!ok)
        printf("halted=%u at %llx rip=%llx dispatches=%llu mxcsr=%x host=%x after=%x wrong=%llu\n",
               c.halted, c.unsupported_address, c.rip, dispatches, c.mxcsr, host_out.mxcsr, after,
               wrong_host);
    }
  return wrong != 0;
}
