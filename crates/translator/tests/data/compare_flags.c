/* Runs each synthetic function (compare_flags/shapes.rs) as its own bytes on the host CPU and as
   lifted C, on the same data, and compares everything they store. The data, from rsi: seven
   registers at 0, four vectors at 0x40, and what the code stores from 0x80: whole registers,
   then 256 conditions at 0x100, the final registers at 0x200 and the called function's result
   at 0x240. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>

typedef struct Case { const char *name; void (*lifted)(Cpu *); uint64_t start; } Case;
#include "cases.h" /* cases, and the image they are in, from IMAGE_START */

enum { DATA = 0x400, BYTES = 0x280, OUTPUT = 0x80, ROUNDS = 400 };
static uint8_t memory[0x1000];
static uint64_t seed = 0x243f6a8885a308d3ull;
static uint64_t next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
int lx_return(Cpu *c, uint64_t slot, uint64_t back, uint64_t site) {
  (void)slot; (void)back; lx_unsupported(c, site, 6); return 1;
}

static uint32_t native(uint8_t *code, uint8_t *data, uint32_t mode) {
  uint32_t kept = _mm_getcsr(), after;
  _mm_setcsr(mode);
  __asm__ volatile("call *%0" : : "r"(code), "S"(data)
    : "rax", "rcx", "rdx", "rdi", "r8", "r9", "r10", "r11",
      "xmm0", "xmm1", "xmm2", "xmm3", "cc", "memory");
  after = _mm_getcsr();
  _mm_setcsr(kept);
  return after;
}

/* Few values, so that each pair of them comes up: less, equal, greater and unordered. */
static void vector(uint8_t *to, int wide) {
  static const uint32_t singles[] = {0, 0x80000000, 0x3f800000, 0x3f800000, 0xbf800000, 0x42c80000,
    0x7f800000, 0x7fc00000, 0x7f800001, 1};
  static const uint64_t doubles[] = {0, 0x8000000000000000ull, 0x3ff0000000000000ull,
    0x3ff0000000000000ull, 0xbff0000000000000ull, 0x4059000000000000ull, 0x7ff0000000000000ull,
    0x7ff8000000000000ull, 0x7ff0000000000001ull, 1};
  for (int i = 0; i < 16; i += 8) {
    uint64_t v = wide ? doubles[next() % 10] : singles[next() % 10] | next() << 32;
    memcpy(to + i, &v, 8);
  }
}

int main(void) {
  static const uint32_t modes[] = {0x1f80, 0x9fc0};
  int count = (int)(sizeof cases / sizeof cases[0]), wrong = 0;
  uint8_t *code = VirtualAlloc(0, sizeof image, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
  if (!code) return 1;
  memcpy(code, image, sizeof image);
  FlushInstructionCache(GetCurrentProcess(), code, sizeof image);
  for (int i = 0; i < count; i++) {
    int bad = 0; char first[160] = "";
    for (int round = 0; round < ROUNDS; round++) {
      uint8_t host[BYTES] = {0}; uint64_t back = 0xdead; Cpu c = {0};
      uint32_t mode = modes[round % 2];
      for (int at = 0; at < 0x40; at += 8) { uint64_t v = next(); memcpy(host + at, &v, 8); }
      for (int at = 0x40; at < 0x80; at += 16) vector(host + at, round / 2 % 2);
      memset(memory, 0, sizeof memory);
      memcpy(memory + DATA, host, sizeof host);
      memcpy(memory + 0x300, &back, 8);
      uint32_t status = native(code + (cases[i].start - IMAGE_START), host, mode);
      c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof memory;
      c.gpr[4] = 0x300; c.gpr[6] = DATA; c.rflags = 2; c.mxcsr = mode; c.rip = cases[i].start;
      lx_guest_call(&c, cases[i].lifted);
      int at = OUTPUT;
      while (at < BYTES && host[at] == memory[DATA + at]) at++;
      int same = at == BYTES && !c.halted && c.rip == back && c.gpr[4] == 0x308 && c.mxcsr == status;
      if (!same && !bad++)
        snprintf(first, sizeof first, "round %d: byte %x, rip %llx, halted %u, mxcsr %x and %x",
                 round, at, (unsigned long long)c.rip, c.halted, c.mxcsr, status);
    }
    if (bad) {
      wrong++;
      printf("WRONG %s: %d of %d rounds, first %s\n", cases[i].name, bad, ROUNDS, first);
    }
  }
  printf("cases=%d wrong=%d\n", count, wrong);
  return 0;
}
