/* mac_reference.c — the Mac-only oracle (docs/13 §2.4). Compiled and run by mac_reference.rs
   against the standalone header and the lifted chunk, with no Windows API and no x86. The plan
   values, the cmpxchg16b specification and a two-thread contention count, and the integer/flag and
   SIMD families over the same edge and random inputs as host_compare/family_oracle. Only the lifted
   side runs here; the result oracle is the instruction's specified result (docs/13 §2.4). */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <string.h>
#include <pthread.h>
#include <mach/mach_time.h>

void f_1000(Cpu *c); /* lock cmpxchg16b [r14], lifted; ends by tail-calling lx_dispatch */
void lx_dispatch(Cpu *c) { (void)c; } /* a bare case is done when it reaches its end */

typedef struct Case {
  const char *name; void (*lifted)(Cpu *);
  int op, w, src; int64_t imm; uint64_t fault;
} Case;
#include "cases.h"

enum { MUL, IMUL1, DIV, IDIV, IMUL2, IMUL3 };
enum { SRC_CX, SRC_AH, SRC_RAX, SRC_RDX }; /* SRC_CX covers a memory operand too */

enum { DATA = 0x200, ROUNDS = 4000, CAS_AT = 0x40, THREADS = 2, BUMPS = 200000 };
static uint8_t memory[0x1000] __attribute__((aligned(16)));
static uint64_t seed = 0x243f6a8885a308d3ull;
static uint64_t next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }
static uint32_t rndq(uint32_t *q) { *q = *q * 1664525u + 1013904223u; return *q; }

static uint64_t mask(int w) { return w == 64 ? ~0ull : ((1ull << w) - 1); }
static int64_t sx(uint64_t v, int w) {
  v &= mask(w); uint64_t s = 1ull << (w - 1); return (int64_t)((v ^ s) - s);
}
/* A 32- or 64-bit register write replaces the whole field (zero-extends); a 16-bit one keeps the
   bits above it (lower.rs `write` / `write_pair`). */
static uint64_t merge(uint64_t old, uint64_t val, int w) {
  if (w == 32 || w == 64) return val & mask(w);
  return (old & ~mask(w)) | (val & mask(w));
}

/* Edge values at each width, small values, and plain random ones (host_compare.rs). */
static uint64_t value(void) {
  static const uint64_t edges[] = {0, 1, 2, 0x7f, 0x80, 0xff, 0x7fff, 0x8000, 0xffff, 0x7fffffff,
      0x80000000, 0xffffffff, 0x7fffffffffffffffull, 0x8000000000000000ull, ~0ull, ~1ull,
      0xffffffffffffff80ull, 0xffffffffffff8000ull, 0xffffffff80000000ull};
  uint64_t pick = next() % 8;
  if (pick < 4) return edges[next() % (sizeof edges / sizeof edges[0])];
  if (pick < 6) return (uint64_t)((int64_t)(next() % 64) - 32);
  return next();
}

/* The specified result of one arithmetic case on rax=r0, rdx=r2, rcx=r1 (and memory = r1). Returns
   1 when the case is a divide error that stops the run with the registers untouched. */
static int expected(const Case *k, uint64_t a, uint64_t b, uint64_t cx, uint64_t *rax,
                    uint64_t *rdx, int *cf, int *of) {
  int w = k->w; uint64_t m = mask(w), operand;
  if (k->src == SRC_AH) operand = (a >> 8) & 0xff;
  else if (k->src == SRC_RAX) operand = a & m;
  else if (k->src == SRC_RDX) operand = b & m;
  else operand = cx & m;
  *cf = 0; *of = 0;
  if (k->op == MUL) {
    if (w == 8) { uint64_t p = (a & 0xff) * operand; *rax = (a & ~0xffffull) | p; *rdx = b;
      *cf = *of = (p >> 8) != 0; return 0; }
    __uint128_t p = (__uint128_t)(a & m) * operand; uint64_t lo = (uint64_t)p & m, hi = (uint64_t)(p >> w) & m;
    *rax = merge(a, lo, w); *rdx = merge(b, hi, w); *cf = *of = hi != 0; return 0;
  }
  if (k->op == IMUL1) {
    if (w == 8) { int64_t p = (int64_t)(int8_t)(a & 0xff) * (int8_t)operand;
      *rax = (a & ~0xffffull) | (uint16_t)p; *rdx = b; *cf = *of = p != (int8_t)p; return 0; }
    __int128 p = (__int128)sx(a, w) * (__int128)sx(operand, w); uint64_t lo = (uint64_t)p & m,
      hi = (uint64_t)(p >> w) & m;
    *rax = merge(a, lo, w); *rdx = merge(b, hi, w); *cf = *of = p != (__int128)sx(lo, w); return 0;
  }
  if (k->op == IMUL2) {
    __int128 p = (__int128)sx(a, w) * (__int128)sx(cx, w);
    *rax = merge(a, (uint64_t)p & m, w); *rdx = b;
    *cf = *of = p != (__int128)sx((uint64_t)p & m, w); return 0;
  }
  if (k->op == IMUL3) { /* the destination is overwritten; the source is r/m, not the destination */
    __int128 p = (__int128)sx(cx, w) * (__int128)sx((uint64_t)k->imm, w);
    *rax = merge(a, (uint64_t)p & m, w); *rdx = b;
    *cf = *of = p != (__int128)sx((uint64_t)p & m, w); return 0;
  }
  if (k->op == DIV) {
    if (w == 8) { uint64_t d = a & 0xffff; if (!operand || (d >> 8) >= operand) return 1;
      uint64_t q = d / operand, r = d % operand;
      *rax = (a & ~0xffffull) | (q | (r << 8)); *rdx = b; return 0; }
    __uint128_t d = ((__uint128_t)(b & m) << w) | (a & m);
    if (!operand || (uint64_t)(d >> w) >= operand) return 1;
    *rax = merge(a, (uint64_t)(d / operand), w); *rdx = merge(b, (uint64_t)(d % operand), w); return 0;
  }
  /* IDIV */
  if (w == 8) { __int128 d = sx(a, 16); int64_t s = sx(operand, 8);
    if (!s || (s == -1 && d < -(__int128)128)) return 1;
    __int128 q = d / s, r = d % s; if (q != (__int128)sx((uint64_t)q, 8)) return 1;
    *rax = (a & ~0xffffull) | (((uint64_t)q & 0xff) | (((uint64_t)r & 0xff) << 8)); *rdx = b; return 0; }
  __int128 d = (__int128)(((__uint128_t)(b & m) << w) | (a & m)); int64_t s = sx(operand, w);
  if (!s || (s == -1 && d < -((__int128)1 << (w - 1)))) return 1;
  __int128 q = d / s, r = d % s; if (q != (__int128)sx((uint64_t)q, w)) return 1;
  *rax = merge(a, (uint64_t)q, w); *rdx = merge(b, (uint64_t)r, w); return 0;
}

/* 1. The plan-defined values: the fixed selectors (Q-M7) and the Mach clock os::read_tsc shares. */
static int check_plan(void) {
  if (lx_segment_selector(1) != 0x33) { puts("plan=selector-cs-not-0x33"); return 1; }
  if (lx_segment_selector(0) != 0x2b || lx_segment_selector(2) != 0x2b ||
      lx_segment_selector(3) != 0x2b) { puts("plan=selector-ds-es-ss-not-0x2b"); return 1; }
  mach_timebase_info_data_t tb = {0};
  if (mach_timebase_info(&tb) != 0 || tb.numer == 0 || tb.denom == 0) {
    puts("plan=timebase-failed"); return 1;
  }
  uint64_t rate = 1000000000ull * tb.denom / tb.numer;
  if (rate != 24000000ull) { printf("plan=rate-%llu\n", (unsigned long long)rate); return 1; }
  uint64_t prev = mach_absolute_time();
  for (int i = 0; i < 1000; i++) {
    uint64_t now = mach_absolute_time();
    if (now < prev) { puts("plan=tsc-not-monotonic"); return 1; }
    prev = now;
  }
  puts("plan=selectors-0x33-0x2b-tsc-24mhz-monotonic");
  return 0;
}

/* 2a. cmpxchg16b against its specification table (compare, exchange, ZF, RDX:RAX write-back). */
static int run_cas16_spec(void) {
  struct Row { uint64_t ml, mh, al, ah, nl, nh; int xch; };
  static const struct Row rows[] = {
    {0x1122334455667788ull, 0x99aabbccddeeff00ull, 0x1122334455667788ull, 0x99aabbccddeeff00ull,
     0x0102030405060708ull, 0x1112131415161718ull, 1},
    {1, 0, 1, 0, ~0ull, 0x7fff, 1},
    {0, ~0ull, 0, ~0ull, 7, 8, 1},
    {0x1122334455667788ull, 0x99aabbccddeeff00ull, 0x1122334455667788ull, 0x99aabbccddeeff01ull,
     1, 2, 0},
    {0x1122334455667788ull, 0, 0x1122334455667789ull, 0, 1, 2, 0},
    {5, 5, 6, 6, 0, 0, 0},
  };
  int count = (int)(sizeof rows / sizeof rows[0]), wrong = 0;
  for (int i = 0; i < count; i++) {
    const struct Row *r = &rows[i];
    memset(memory, 0, sizeof memory);
    memcpy(memory + CAS_AT, &r->ml, 8); memcpy(memory + CAS_AT + 8, &r->mh, 8);
    Cpu c = {0}; c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof memory;
    c.gpr[14] = CAS_AT; c.gpr[0] = r->al; c.gpr[2] = r->ah; c.gpr[3] = r->nl; c.gpr[1] = r->nh;
    c.rflags = 2;
    f_1000(&c);
    uint64_t ml, mh; memcpy(&ml, memory + CAS_AT, 8); memcpy(&mh, memory + CAS_AT + 8, 8);
    int zf = (c.rflags & 0x40) != 0, bad = 0;
    if (r->xch) { /* a hit stores the new value and keeps RDX:RAX */
      if (!zf || c.gpr[0] != r->al || c.gpr[2] != r->ah || ml != r->nl || mh != r->nh) bad = 1;
    } else { /* a miss keeps the memory and writes it back to RDX:RAX */
      if (zf || ml != r->ml || mh != r->mh || c.gpr[0] != r->ml || c.gpr[2] != r->mh) bad = 1;
    }
    if (bad) { printf("cmpxchg16b spec row %d wrong\n", i); wrong++; }
  }
  printf("cmpxchg16b=spec-rows-%d-wrong-%d\n", count, wrong);
  return wrong != 0;
}

/* 2b. Two threads bump one 16-byte counter through the lifted cmpxchg16b; none may be lost. */
static int stopped;
static void *bump(void *arg) {
  Cpu c = {0}; c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof memory;
  c.gpr[14] = CAS_AT; uint64_t low = 0, high = 0; int won = 0;
  (void)arg;
  while (won < BUMPS) {
    c.gpr[0] = low; c.gpr[2] = high; c.gpr[3] = low + 1; c.gpr[1] = high; c.rflags = 2;
    f_1000(&c); low = c.gpr[0]; high = c.gpr[2];
    if (c.rflags & 0x40) won++;
  }
  if (c.halted) stopped = 1;
  return NULL;
}
static int run_cas16_contention(void) {
  memset(memory, 0, sizeof memory);
  pthread_t t[THREADS];
  for (uintptr_t i = 0; i < THREADS; i++) pthread_create(&t[i], 0, bump, (void *)i);
  for (int i = 0; i < THREADS; i++) pthread_join(t[i], 0);
  uint64_t low; memcpy(&low, memory + CAS_AT, 8);
  printf("cmpxchg16b=lost-updates-%llu\n",
         (unsigned long long)((uint64_t)THREADS * BUMPS - low));
  return stopped != 0;
}

/* 3. The integer, flag and SIMD families over the sibling tests' edge and random inputs. */
static int run_families(void) {
  int count = (int)(sizeof cases / sizeof cases[0]), wrong = 0, halted = 0;
  for (int i = 0; i < count; i++) {
    const Case *k = &cases[i];
    for (int r = 0; r < ROUNDS; r++) {
      uint64_t in0 = value(), in1 = value(), in2 = value();
      if (r % 4 == 1) in1 = 0;
      if (r % 4 == 2) in1 = (int64_t)in0 < 0 ? ~0ull : 0;
      if (r == 0) { in0 = 0; in1 = 1ull << 63; in2 = ~0ull; }
      uint64_t rax_e, rdx_e; int cf_e, of_e;
      int halt = expected(k, in0, in1, in2, &rax_e, &rdx_e, &cf_e, &of_e);
      memset(memory, 0, sizeof memory);
      uint64_t in[3] = {in0, in1, in2}; memcpy(memory + DATA, in, sizeof in);
      uint64_t back = 0xdead; memcpy(memory + 0x100, &back, 8);
      for (size_t at = 0x20; at < 0x80; at += 8) { uint64_t v = next(); memcpy(memory + DATA + at, &v, 8); }
      Cpu c = {0}; c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof memory;
      c.gpr[4] = 0x100; c.gpr[6] = DATA; c.rflags = 2; c.mxcsr = 0x1f80;
      k->lifted(&c);
      int bad = 0;
      if (halt) { halted++;
        if (!c.halted || c.unsupported_class != 4 || c.rip != k->fault ||
            c.gpr[0] != in0 || c.gpr[1] != in2 || c.gpr[2] != in1) bad = 1;
      } else {
        const int checkf = k->op != DIV && k->op != IDIV;
        if (c.halted || c.rip != 0xdead || c.gpr[0] != rax_e || c.gpr[2] != rdx_e ||
            c.gpr[1] != in2) bad = 1;
        else if (checkf) {
          uint8_t cf, of; memcpy(&cf, memory + DATA + 0x98, 1); memcpy(&of, memory + DATA + 0x99, 1);
          if (cf != (cf_e != 0) || of != (of_e != 0)) bad = 1;
        }
      }
      if (bad && wrong++ == 0)
        printf("WRONG %-20s round %d in=%016llx %016llx %016llx halt=%d\n", k->name, r,
               (unsigned long long)in0, (unsigned long long)in1, (unsigned long long)in2, halt);
    }
  }
  printf("families=integer-cases-%d-wrong-%d-halts-%d\n", count, wrong, halted);
  return wrong != 0;
}

/* 3b. The SIMD helpers over edge and random inputs, then the canonical-NaN deviation by name. */
static int run_simd(void) {
  Cpu c = {0}; c.mxcsr = 0x1f80; uint32_t s = 9;
  const uint32_t edge[] = {0, 0x80000000u, 0x7f800000u, 0xff800000u, 0x7fc12345u, 1, 0x80000001u};
  for (unsigned k = 0; k < 10000; k++) {
    for (unsigned i = 0; i < 8; i++) {
      uint32_t a = k < 7 ? edge[k] : rndq(&s), b = rndq(&s);
      memcpy(c.ymm[1].bytes + i * 4, &a, 4); memcpy(c.ymm[2].bytes + i * 4, &b, 4);
    }
    lx_vec_compare(&c, 0, 1, 0, 2, 0, 16, 4, 0, 3, 0);
    lx_vec_shuffle(&c, LX_SHUFPS, 0, 1, 0, 2, 0, 16, 4, 0x1b, 0);
    lx_vec_dot(&c, 0, 1, 0, 2, 0, 16, 4, 0xf1, 0);
    lx_vec_shift(&c, 0, 0, 1, 0, 16, 4, 7, 0, 0);
    lx_vec_shuffle(&c, LX_UNPACK_LO, 0, 1, 0, 2, 0, 16, 4, 0, 0);
    lx_vec_blend(&c, 0, 1, 0, 2, 0, 16, 4, 5, 0, 0);
    lx_vec_integer_ext(&c, LX_IEQ, 0, 0, 1, 0, 2, 0, 16, 4, 0);
    lx_vec_pack(&c, 0, 0, 1, 0, 2, 0, 16, 4, 2, 0);
    lx_vec_widen(&c, 0, 0, 1, 0, 16, 1, 4, 0);
    (void)lx_pcmpstr(&c, 1, 0, 2, 0, INT_MIN, INT_MIN, 0x08, 0);
    (void)lx_pcmpstr(&c, 1, 0, 2, 0, INT_MIN, INT_MIN, 0x48, 1);
    lx_vec_approx(&c, 0, 0, 0, 1, 0, 16, 0, 0);
    lx_vec_fma(&c, 0, 213, 0, 2, 0, 1, 0, 32, 4, 0);
    lx_f32_to_f16(&c, 0, 0, 1, 0, 16, 0);
    lx_f16_to_f32(&c, 0, 0, 0, 16, 0);
    lx_vec_cvt(&c, LX_F32_I32, 0, 0, 1, 0, 16, 16, 1, 0, 0);
    uint32_t one = 0x3f800000u, zero = 0;
    memcpy(c.ymm[1].bytes, &zero, 4); memcpy(c.ymm[3].bytes, &one, 4);
    lx_vec_fp(&c, LX_VDIV, 0, 1, 0, 2, 0, 16, 4, 1, 0);
    lx_vec_fp(&c, LX_VMUL, 0, 1, 0, 2, 0, 16, 4, 1, 0);
    if (c.halted) { puts("simd=halted"); return 1; }
  }
  /* §2.2 item 6: the portable lane keeps only the sign of a NaN, not the payload. */
  uint32_t pos = lx_f32_bits(lx_nan32(lx_bits_f32(0x7fc12345u)));
  uint32_t neg = lx_f32_bits(lx_nan32(lx_bits_f32(0xffc12345u)));
  uint64_t posd = lx_f64_bits(lx_nan64(lx_bits_f64(0x7ff8123456789abcull)));
  if (pos != 0x7fc00000u || neg != 0xffc00000u || posd != 0x7ff8000000000000ull) {
    puts("nan=non-canonical"); return 1;
  }
  puts("simd=edge-random-no-halt"); puts("nan=canonical-quiet-sign-kept");
  return 0;
}

int main(void) {
  int bad = 0;
  bad |= check_plan();
  bad |= run_cas16_spec();
  bad |= run_cas16_contention();
  bad |= run_families();
  bad |= run_simd();
  return bad;
}
