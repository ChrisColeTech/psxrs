/* Times each lifted function of lift_cost.s and prints the fastest of several runs, in
   nanoseconds a round, with a hash of the guest memory each leaves. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>

void f_1000(Cpu *c); void f_1100(Cpu *c); void f_1200(Cpu *c); void f_1300(Cpu *c);
void f_1400(Cpu *c); void f_1500(Cpu *c); void f_1600(Cpu *c); void f_1700(Cpu *c);
void f_1800(Cpu *c);
static const struct { const char *name; void (*lifted)(Cpu *); uint64_t rounds; } cases[] = {
  {"integer", f_1000, 2000000}, {"memory", f_1100, 60000}, {"string", f_1200, 20000},
  {"scalar-fp", f_1300, 20000}, {"vector128", f_1400, 60000}, {"vector256", f_1500, 60000},
  {"x87", f_1600, 1000}, {"locked", f_1700, 400000}, {"calls", f_1800, 1000000},
};
enum { RUNS = 7, BUFFER = 0x1000, MEMORY = 0x4000 };
static _Alignas(4096) uint8_t memory[MEMORY];
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
int lx_return(Cpu *c, uint64_t slot, uint64_t back, uint64_t site) { /* every call returns */
  (void)slot; (void)back; lx_unsupported(c, site, 8); return 1;
}

int main(void) {
  LARGE_INTEGER hz, start, end;
  QueryPerformanceFrequency(&hz);
  for (size_t i = 0; i < sizeof cases / sizeof *cases; i++) {
    double best = 1e30;
    uint64_t hash = 14695981039346656037ull;
    for (int run = 0; run < RUNS; run++) {
      static Cpu c;
      memset(&c, 0, sizeof c); memset(memory, 0, sizeof memory);
      for (uint32_t k = 0; k < 1024; k++) {
        float v = 0.25f + (float)(k % 7) * 0.01f; memcpy(memory + BUFFER + k * 4, &v, 4);
      }
      c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = MEMORY;
      c.mxcsr = 0x9fc0; c.x87.control = 0x37f; c.x87.tag = 0xffff; c.rflags = 0x202;
      c.gpr[4] = 0x3000; c.gpr[6] = cases[i].rounds; c.gpr[7] = BUFFER;
      QueryPerformanceCounter(&start);
      lx_guest_call(&c, cases[i].lifted);
      QueryPerformanceCounter(&end);
      double ns = (double)(end.QuadPart - start.QuadPart) * 1e9 / (double)hz.QuadPart;
      if (ns < best) best = ns;
      if (c.halted) { printf("%s stopped at %llx\n", cases[i].name, c.unsupported_address); return 1; }
    }
    for (size_t k = 0; k < MEMORY; k++) hash = (hash ^ memory[k]) * 1099511628211ull;
    printf("%s %.3f %016llx\n", cases[i].name, best / (double)cases[i].rounds, hash);
  }
  return 0;
}
