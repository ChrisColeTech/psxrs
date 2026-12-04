/* Runs each case on the host CPU and as lifted C from the same state, at the same addresses, so
   the return addresses on the stack are the same too (call_compare.rs). */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>
#include "host_state.h"

typedef struct Function {
  const char *name; void (*lifted)(Cpu *); uint64_t address;
  int rule; /* 0: only called by others. 1: compared. 2: compared without the status flags.
               3: emit_flow.rs decides it; a difference is printed, not counted.
               4: ends where the next one starts; compared. 5: must stop at its end. */
  int length; uint8_t code[64];
} Function;
#include "call_cases.h" /* functions[], and LEAF, the address of the function they call */

enum { COUNT = sizeof functions / sizeof *functions, WINDOW = 1024, ROUNDS = 2000, FLAGS = 0xcd5 };
static _Alignas(64) uint8_t memory[WINDOW];
static uint64_t seed = 0x243f6a8885a308d3ull;
static uint64_t next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }

void lx_dispatch(Cpu *c) {
  for (int i = 0; i < COUNT; i++)
    if (functions[i].address == c->rip) { functions[i].lifted(c); return; }
  lx_unsupported(c, c->rip, 6);
}

void lx_host_return(Cpu *c, uint64_t slot, uint64_t back);
void lx_lost(const Cpu *c, uint64_t slot, uint64_t back, uint64_t site, uint32_t class) {
  (void)c; (void)slot; (void)back; (void)site; (void)class; /* the run is halted: that is wrong */
}

static int run(const Function *f, char *why, size_t n) {
  static uint8_t before[WINDOW], host_memory[WINDOW];
  static Cpu c;
  uint64_t leaf = LEAF, back = (uint64_t)(uintptr_t)host_exit;
  uint8_t *stack = memory + 512;
  memset(&host_in, 0, sizeof host_in); memset(&c, 0, sizeof c);
  for (int i = 0; i < 16; i++) host_in.gpr[i] = next() >> (next() % 64);
  if (next() % 2) host_in.gpr[1] = 0;
  for (int i = 0; i < WINDOW; i += 8) { uint64_t v = next(); memcpy(memory + i, &v, 8); }
  memcpy(stack, &back, 8); memcpy(memory + 64, &leaf, 8);
  host_in.gpr[0] = leaf;
  host_in.gpr[4] = (uint64_t)(uintptr_t)stack;
  host_in.gpr[7] = (uint64_t)(uintptr_t)(memory + 64);
  host_in.rflags = 0x202 | (next() & FLAGS & ~0x400ull); host_in.mxcsr = 0x1f80;
  uint16_t control = 0x37f; uint32_t mxcsr = 0x1f80;
  memcpy(host_in.fx, &control, 2); memcpy(host_in.fx + 24, &mxcsr, 4);
  memcpy(before, memory, WINDOW);
  host_code = f->address;
  if (f->rule != 5) host_run();
  memcpy(host_memory, memory, WINDOW); memcpy(memory, before, WINDOW);
  memcpy(c.gpr, host_in.gpr, sizeof c.gpr);
  c.rflags = host_in.rflags; c.mxcsr = host_in.mxcsr; c.memory_size = ~0ull;
  c.x87.control = 0x37f; c.x87.tag = 0xffff;
  c.stack_base = (uint64_t)(uintptr_t)memory; c.stack_size = WINDOW;
  lx_guest_call(&c, f->lifted);
  lx_host_return(&c, host_in.gpr[4], back);
#define DIFFERENT(what, at, a, b) { snprintf(why, n, what "%d lifted=%llx host=%llx", at, \
    (unsigned long long)(a), (unsigned long long)(b)); return 1; }
  if (f->rule == 5) {
    uint64_t end = f->address + f->length;
    if (c.halted && c.unsupported_class == 6 && c.unsupported_address == end) return 0;
    DIFFERENT("did not stop at its end, halted ", (int)c.halted, c.unsupported_address, end)
  }
  if (c.halted) DIFFERENT("stopped, class ", (int)c.unsupported_class, c.unsupported_address, 0)
  if (c.rip != back) DIFFERENT("returns to ", 0, c.rip, back)
  for (int i = 0; i < 16; i++)
    if (c.gpr[i] != host_out.gpr[i]) DIFFERENT("r", i, c.gpr[i], host_out.gpr[i])
  if (f->rule != 2 && ((c.rflags ^ host_out.rflags) & FLAGS))
    DIFFERENT("flags", 0, c.rflags & FLAGS, host_out.rflags & FLAGS)
  for (int i = 0; i < WINDOW; i++)
    if (memory[i] != host_memory[i]) DIFFERENT("memory ", i - 512, memory[i], host_memory[i])
  return 0;
}

int main(void) {
  int compared = 0, wrong = 0, reported = 0;
  size_t size = functions[COUNT - 1].address - functions[0].address + 0x1000;
  uint8_t *code = VirtualAlloc((void *)functions[0].address, size, MEM_COMMIT | MEM_RESERVE,
                               PAGE_EXECUTE_READWRITE);
  if ((uint64_t)(uintptr_t)code != functions[0].address) return 2;
  for (int i = 0; i < COUNT; i++)
    memcpy((void *)(uintptr_t)functions[i].address, functions[i].code, functions[i].length);
  FlushInstructionCache(GetCurrentProcess(), code, size);
  for (int i = 0; i < COUNT; i++) {
    const Function *f = &functions[i];
    char first[200] = "", why[200];
    int bad = 0;
    if (!f->rule) continue;
    for (int round = 0; round < ROUNDS; round++)
      if (run(f, why, sizeof why) && !bad++) memcpy(first, why, sizeof first);
    if (f->rule == 3) reported += bad != 0; else { compared++; wrong += bad != 0; }
    if (bad) printf("%s %s: %d inputs, %s\n", f->rule == 3 ? "REPORTED" : "WRONG", f->name, bad, first);
    fflush(stdout);
  }
  printf("compared=%d wrong=%d reported=%d\n", compared, wrong, reported);
  return 0;
}
