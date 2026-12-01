/* Runs each case's bytes on the host CPU and as lifted C from the same whole state, at the same
   addresses (form_compare/main.rs). One line per case: how many inputs differ and the first. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <stdlib.h>
#include <windows.h>

enum { PLAIN, SHIFT, SCAN, BIT_STRING, STRINGS, POPF, MXCSR, APPROXIMATE, X87, DOT };
typedef struct Case {
  int form; const char *name; void (*lifted)(Cpu *); uint64_t address;
  int rule, base, size, width, shift, count, index; /* index: a bit string's register */
  int skip_register, skip_bytes; uint32_t undefined; int length; uint8_t code[16];
} Case;
#include "cases.h"

typedef struct __attribute__((aligned(64))) State {
  uint64_t gpr[16], rflags; uint32_t mxcsr, pad[13];
  uint8_t ymm[16][32]; /* at 192 */
  uint8_t fx[512];     /* at 704 */
} State;
_Static_assert(offsetof(State, ymm) == 192 && offsetof(State, fx) == 704, "the assembly's offsets");
State host_in, host_out;
uint64_t host_code, host_rsp;
void host_run(void);
extern char host_exit[];
#define GPR(op, n, r) op(n, r)
#define IN(n, r) "mov host_in+8*" #n "(%rip),%" #r "\n"
#define OUT(n, r) "mov %" #r ",host_out+8*" #n "(%rip)\n"
#define REGISTERS(op) op(0,rax) op(1,rcx) op(2,rdx) op(3,rbx) op(5,rbp) op(6,rsi) op(7,rdi) \
  op(8,r8) op(9,r9) op(10,r10) op(11,r11) op(12,r12) op(13,r13) op(14,r14) op(15,r15)
#define YIN(n) "vmovdqu host_in+192+32*" #n "(%rip),%ymm" #n "\n"
#define YOUT(n) "vmovdqu %ymm" #n ",host_out+192+32*" #n "(%rip)\n"
#define VECTORS(op) op(0) op(1) op(2) op(3) op(4) op(5) op(6) op(7) \
  op(8) op(9) op(10) op(11) op(12) op(13) op(14) op(15)
#define SAVE(n) "movaps %xmm" #n ",16*(" #n "-6)(%rsp)\n"
#define LOAD(n) "movaps 16*(" #n "-6)(%rsp),%xmm" #n "\n"
#define KEPT(op) op(6) op(7) op(8) op(9) op(10) op(11) op(12) op(13) op(14) op(15)
__asm__(".globl host_run\n.globl host_exit\nhost_run:\n"
  "push %rbx\npush %rbp\npush %rdi\npush %rsi\npush %r12\npush %r13\npush %r14\npush %r15\n"
  "sub $168,%rsp\n" KEPT(SAVE) "stmxcsr 160(%rsp)\nmov %rsp,host_rsp(%rip)\n"
  "fxrstor64 host_in+704(%rip)\n" VECTORS(YIN) "ldmxcsr host_in+136(%rip)\n"
  "pushq host_in+128(%rip)\npopfq\n" REGISTERS(IN) "mov host_in+32(%rip),%rsp\n"
  "jmp *host_code(%rip)\n"
  "host_exit:\n" REGISTERS(OUT) "mov %rsp,host_out+32(%rip)\nmov host_rsp(%rip),%rsp\n"
  "pushfq\npopq host_out+128(%rip)\ncld\nstmxcsr host_out+136(%rip)\n" VECTORS(YOUT)
  "fxsave64 host_out+704(%rip)\nvzeroupper\nfninit\nldmxcsr 160(%rsp)\n" KEPT(LOAD)
  "add $168,%rsp\npop %r15\npop %r14\npop %r13\npop %r12\npop %rsi\npop %rdi\npop %rbp\npop %rbx\n"
  "ret\n");

enum { REGION = 0x20000, WINDOW = 1024, FLAGS = 0xcd5 };
static uint8_t *end, *code;
static struct { int hit; DWORD kind; uint64_t rip; } fault;
static uint64_t seed = 0x243f6a8885a308d3ull;
static uint64_t next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }

static LONG CALLBACK on_fault(EXCEPTION_POINTERS *e) {
  CONTEXT *x = e->ContextRecord;
  if (x->Rip < host_code || x->Rip >= host_code + 16) return EXCEPTION_CONTINUE_SEARCH;
  fault.hit = 1; fault.kind = e->ExceptionRecord->ExceptionCode; fault.rip = x->Rip;
  x->Rip = (uint64_t)(uintptr_t)host_exit;
  return EXCEPTION_CONTINUE_EXECUTION;
}

static uint64_t integer(void) {
  static const uint64_t edges[] = {0, 1, 2, 0x7f, 0x80, 0xff, 0x100, 0x7fff, 0x8000, 0xffff,
    0x7fffffff, 0x80000000, 0xffffffff, 0x100000000ull, 0x7fffffffffffffffull,
    0x8000000000000000ull, ~0ull, ~1ull, 0xffffffffffffff80ull, 0xffffffffffff8000ull,
    0xffffffff80000000ull, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 0x0808, 0x2004};
  uint64_t pick = next() % 8;
  if (pick < 4) return edges[next() % (sizeof edges / sizeof *edges)];
  return pick < 6 ? (uint64_t)((int64_t)(next() % 160) - 80) : next();
}
static uint32_t single(void) {
  static const uint32_t v[] = {0, 0x80000000, 0x3f800000, 0xbf800000, 0x3fc00000, 0xc0200000,
    0x3f000000, 1, 0x80000001, 0x7fffff, 0x800000, 0x7f7fffff, 0xff7fffff, 0x7f800000, 0xff800000,
    0x7fc00000, 0xffc00001, 0x7fc12345, 0x7f800001, 0xffa00000, 0x4f000000, 0xcf000000, 0x4effffff,
    0x4f000001, 0xcf000001, 0x5f000000, 0xdf000000, 0x477fe000, 0x477ff000, 0x47800000, 0x33800000,
    0x33000000, 0x33000001, 0x387fc000, 0x38800000, 0x40490fdb, 0x4b000001, 0x3effffff};
  return next() % 3 ? v[next() % (sizeof v / sizeof *v)] : (uint32_t)next();
}
static uint64_t twice(void) {
  static const uint64_t v[] = {0, 1ull << 63, 0x3ff0000000000000, 0xbff8000000000000,
    0x3fe0000000000000, 0xc004000000000000, 1, 0x800fffffffffffff, 0x0010000000000000,
    0x7fefffffffffffff, 0xffefffffffffffff, 0x7ff0000000000000, 0xfff0000000000000,
    0x7ff8000000000000, 0xfff8000000000001, 0x7ff8123400000000, 0x7ff0000000000001,
    0xfff4000000000000, 0x41dfffffffc00000, 0x41dfffffffe00000, 0x41e0000000000000,
    0xc1e0000000000000, 0xc1e0000000100000, 0xc1e0000000200000, 0x43e0000000000000,
    0xc3e0000000000000, 0x43dfffffffffffff, 0x47efffffe0000000, 0x47effffff0000000,
    0x36a0000000000000, 0x3690000000000001, 0x380fffffffffffff, 0x400921fb54442d18};
  return next() % 3 ? v[next() % (sizeof v / sizeof *v)] : next();
}
static uint64_t lanes(int kind) {
  switch (kind) {
    case 0: { uint64_t low = single(); return low | (uint64_t)single() << 32; }
    case 1: return twice();
    case 2: return next();
    case 3: return integer();
    case 4: return (integer() & 0xffffffff) | integer() << 32;
    case 5: { uint64_t v = 0; for (int i = 0; i < 4; i++) v = v << 16 | (integer() & 0xffff); return v; }
    default: { uint64_t v = 0; for (int i = 0; i < 8; i++) v = v << 8 | (integer() & 0xff); return v; }
  }
}
static long double extended(void) {
  double v; uint64_t q = next() % 2 ? twice() : 0x4000000000000000ull + (next() >> 12);
  memcpy(&v, &q, 8);
  return next() % 2 ? (long double)v : (long double)v / 3;
}

#include "form_compare_round.h"

int main(int argc, char **argv) {
  int rounds = argc > 1 ? atoi(argv[1]) : 1000, count = (int)(sizeof cases / sizeof *cases);
  uint8_t *region = VirtualAlloc(0, REGION + 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
  DWORD old;
  code = VirtualAlloc((void *)cases[0].address, (size_t)count * 64, MEM_COMMIT | MEM_RESERVE,
                      PAGE_EXECUTE_READWRITE);
  if (!region || !code || (uint64_t)(uintptr_t)code != cases[0].address) return 2;
  end = region + REGION;
  if (!VirtualProtect(end, 0x1000, PAGE_NOACCESS, &old)) return 3;
  AddVectoredExceptionHandler(1, on_fault);
  for (int i = 0; i < count; i++) {
    uint8_t *at = (uint8_t *)(uintptr_t)cases[i].address;
    uint64_t target = (uint64_t)(uintptr_t)host_exit;
    static const uint8_t jump[] = {0xff, 0x25, 0, 0, 0, 0}; /* jmp [rip+0] */
    memcpy(at, cases[i].code, cases[i].length);
    memcpy(at + cases[i].length, jump, 6); memcpy(at + cases[i].length + 6, &target, 8);
  }
  FlushInstructionCache(GetCurrentProcess(), code, (size_t)count * 64);
  for (int i = 0; i < count; i++) {
    const Case *k = &cases[i];
    int bad = 0, faults = 0, status = 0; char first[300] = "-", why[300];
    seed = 0x243f6a8885a308d3ull + (uint64_t)k->form * 2654435761u;
    for (int round = 0; round < rounds; round++) {
      int result = run_round(k, round, why, sizeof why);
      faults += fault.hit; status += (result & 2) != 0;
      if ((result & 1) && !bad++) memcpy(first, why, sizeof first);
    }
    printf("R\t%d\t%s\t%d\t%d\t%d\t%lx\t%s\n", k->form, k->name, bad, status, faults,
           faults ? fault.kind : 0ul, first);
    fflush(stdout);
  }
  return 0;
}
