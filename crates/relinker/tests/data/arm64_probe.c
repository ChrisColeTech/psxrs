/* arm64_probe.c — the B-0 reference comparison (docs/13 §5.2). Lane A is the C the translator
   emits for the same x86-64 bytes, compiled and run here; Lane B is the arm64 the relinker emits,
   assembled and run here. Both run over the same edge + random inputs; the harness compares the
   register file, the four flags the AArch64 NZCV holds (CF/ZF/SF/OF), and the memory. Zero
   mismatches and zero sanitizer reports is the exit gate; the shapes are named in cases.h. */
#include "psxrs_cpu.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "cases.h"

void lx_dispatch(Cpu *c) { (void)c; }
int lx_return(Cpu *c, uint64_t slot, uint64_t back, uint64_t site) {
  (void)c; (void)slot; (void)back; (void)site; return 1;
}

enum { MEM_BYTES = 0x1000, STACK_AT = 0x40, ROUNDS = 2000, FLAG_MASK = 0x8C1 };
enum { K_ADD, K_LOAD, K_STORE, K_JE, K_CALL, K_RET };

static uint8_t mem[MEM_BYTES] __attribute__((aligned(16)));
static uint8_t mem_backup[MEM_BYTES];
static uint64_t seed;
static uint64_t next(void) {
  seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed;
}

/* Edge values at each width, small values, then plain random (mac_reference.c's `value`). */
static uint64_t value(void) {
  static const uint64_t edges[] = {0, 1, 2, 0x7f, 0x80, 0xff, 0x7fff, 0x8000, 0xffff, 0x7fffffff,
    0x80000000, 0xffffffff, 0x7fffffffffffffffull, 0x8000000000000000ull, ~0ull, ~1ull,
    0xffffffffffffff80ull, 0xffffffffffff8000ull, 0xffffffff80000000ull};
  uint64_t pick = next() % 8;
  if (pick < 4) return edges[next() % (sizeof edges / sizeof edges[0])];
  if (pick < 6) return (uint64_t)((int64_t)(next() % 64) - 32);
  return next();
}

/* x86 rflags <-> AArch64 NZCV, through the four flags both instruction sets define. */
static uint64_t to_nzcv(uint64_t f) {
  return (((f >> 7) & 1) << 31) | (((f >> 6) & 1) << 30) | ((f & 1) << 29) |
         (((f >> 11) & 1) << 28);
}
static uint64_t from_nzcv(uint64_t n) {
  return (((n >> 31) & 1) << 7) | (((n >> 30) & 1) << 6) | (((n >> 29) & 1)) |
         (((n >> 28) & 1) << 11);
}

/* Every shape ends in `ret`, so `r4` is always a valid guest stack inside `mem`; the load/store
   shape uses `rdx` as its address. `memory_base = 0`, so a guest address is the host pointer. */
static void seed_layout(int kind, uint64_t *gpr) {
  if (kind == K_LOAD || kind == K_STORE) gpr[2] = (uint64_t)(uintptr_t)mem;
  gpr[4] = (uint64_t)(uintptr_t)(mem + STACK_AT);
}

static int compare(const Case *k, int round, const uint64_t *a, uint64_t af, const uint8_t *am,
                   const uint64_t *b, uint64_t bf, uint64_t arip, uint64_t expected_rip) {
  int bad = 0;
  for (int i = 0; i < 16; i++) {
    if (i == 4) continue; /* the x86 ret pops rsp; the arm64 ret uses x30, so rsp differs */
    if (a[i] != b[i]) {
      if (!bad) printf("WRONG %-6s round %d gpr%02d a=%016llx b=%016llx\n", k->name, round, i,
                       (unsigned long long)a[i], (unsigned long long)b[i]);
      bad = 1;
    }
  }
  if (af != bf) {
    if (!bad) printf("WRONG %-6s round %d flags a=%03llx b=%03llx\n", k->name, round,
                     (unsigned long long)af, (unsigned long long)bf);
    bad = 1;
  }
  if (k->kind != K_CALL && memcmp(am, mem, MEM_BYTES) != 0) {
    if (!bad) printf("WRONG %-6s round %d memory\n", k->name, round);
    bad = 1;
  }
  if (k->kind == K_RET && arip != expected_rip) {
    if (!bad) printf("WRONG %-6s round %d rip a=%016llx want=%016llx\n", k->name, round,
                     (unsigned long long)arip, (unsigned long long)expected_rip);
    bad = 1;
  }
  return bad;
}

static int run_case(const Case *k) {
  int wrong = 0;
  seed = 0x243f6a8885a308d3ull ^ (uint64_t)(uintptr_t)k->lane_a;
  for (int round = 0; round < ROUNDS; round++) {
    uint64_t gpr[16];
    for (int i = 0; i < 16; i++) gpr[i] = value();
    uint64_t flags = next() & FLAG_MASK;
    seed_layout(k->kind, gpr);
    for (int i = 0; i < MEM_BYTES; i++) mem[i] = (uint8_t)next();
    uint64_t planted = value();
    if (k->kind == K_LOAD) memcpy(mem, &planted, 8);
    if (k->kind == K_RET) memcpy(mem + STACK_AT, &planted, 8);
    memcpy(mem_backup, mem, MEM_BYTES);

    Cpu c = {0};
    memcpy(c.gpr, gpr, sizeof gpr);
    c.memory_base = 0; c.memory_size = ~0ull; c.rflags = flags | 2;
    k->lane_a(&c);
    uint64_t a_gpr[16], a_flags = c.rflags & FLAG_MASK, a_rip = c.rip;
    uint8_t a_mem[MEM_BYTES];
    memcpy(a_gpr, c.gpr, sizeof a_gpr);
    memcpy(a_mem, mem, MEM_BYTES);

    memcpy(mem, mem_backup, MEM_BYTES);
    uint64_t b_gpr[16], b_nzcv = 0;
    memcpy(b_gpr, gpr, sizeof b_gpr);
    k->lane_b(b_gpr, to_nzcv(flags), &b_nzcv);

    wrong += compare(k, round, a_gpr, a_flags, a_mem, b_gpr, from_nzcv(b_nzcv), a_rip,
                     k->kind == K_RET ? planted : 0);
  }
  return wrong;
}

int main(void) {
  int bad = 0, total = 0;
  for (int i = 0; i < case_count; i++) {
    bad += run_case(&cases[i]);
    total++;
  }
  printf("arm64-probe cases=%d rounds=%d mismatches=%d\n", total, ROUNDS, bad);
  return bad != 0;
}
