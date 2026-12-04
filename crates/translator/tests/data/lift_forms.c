/* Times each one-instruction loop of lift_forms.s and prints the fastest of several runs, in
   nanoseconds a pass. A form this version cannot run prints -1. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>
#include "lift_forms.h" /* functions[]: the address of each, in the order of lift_forms.s */

static const char *const names[] = {
  "sar_rax_cl", "shl_eax_imm", "shr_ax_cl", "rol_eax_imm", "shld_rax", "adc_rax", "sbb_eax",
  "neg_rax", "tzcnt_eax", "lzcnt_rax", "popcnt_eax", "andn_eax", "bextr_eax", "bts_mem_reg",
  "cvttss2si", "pextrd", "cvtsi2ss", "cvtdq2ps", "vcvtph2ps", "ucomiss", "roundss", "roundps",
  "rcpss", "shufpd", "pinsrd", "pshufd", "haddps", "dpps", "blendps", "psubusb",
  "vextractf128", "vinsertf128", "vbroadcastsd", "vpmaskmovd_store", "vpmaskmovd_load",
  "vfmadd213ss", "vfmadd231ps_ymm", "fxch", "frndint", "fsqrt", "fadd_st", "fadd_m32", "fst_m32",
  "fist_m32", "lock_inc", "lock_xadd", "lock_cmpxchg", "xchg_mem", "lock_cmpxchg16b", "pause",
};
enum { COUNT = sizeof functions / sizeof *functions, RUNS = 7, PASSES = 100000 };
_Static_assert(COUNT == sizeof names / sizeof *names, "one name for each function");
static _Alignas(4096) uint8_t memory[0x4000];
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }

int main(void) {
  LARGE_INTEGER hz, start, end;
  QueryPerformanceFrequency(&hz);
  for (int i = 0; i < COUNT; i++) {
    double best = 1e30;
    for (int run = 0; run < RUNS; run++) {
      static Cpu c;
      memset(&c, 0, sizeof c); memset(memory, 0, sizeof memory);
      for (int k = 0; k < 64; k++) { float v = 0.25f; memcpy(memory + 0x2000 + k * 4, &v, 4); }
      for (int k = 0; k < 16; k++) for (int j = 0; j < 8; j++) {
        uint32_t v = k ? 0x3e800000 : 0x80000000u * (j & 1); memcpy(c.ymm[k].bytes + j * 4, &v, 4);
      }
      c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof memory;
      c.mxcsr = 0x9fc0; c.x87.control = 0x37f; c.rflags = 0x202;
      for (int k = 0; k < 8; k++) { long double v = 1; memcpy(&c.x87.registers[k], &v, 10); }
      c.gpr[0] = 0x123456789abcdefull; c.gpr[1] = 3; c.gpr[2] = 0x804;
      c.gpr[4] = 0x3000; c.gpr[6] = PASSES; c.gpr[7] = 0x2000;
      QueryPerformanceCounter(&start);
      lx_guest_call(&c, functions[i]);
      QueryPerformanceCounter(&end);
      double ns = (double)(end.QuadPart - start.QuadPart) * 1e9 / (double)hz.QuadPart / PASSES;
      if (c.halted) { best = -1; break; }
      if (ns < best) best = ns;
    }
    printf("%s %.3f -\n", names[i], best);
  }
  return 0;
}
