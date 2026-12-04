/* Runs each case's bytes on the host CPU and as lifted C on the same inputs (host_compare.rs).
   Every differing case is reported once, with its first difference and how many inputs differ. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>

typedef struct Case {
  const char *name; void (*lifted)(Cpu *); uint64_t start;
  int flags; size_t instruction, length, resume; uint8_t code[0x100];
} Case;
#include "cases.h"

enum { DATA = 0x200, DATA_BYTES = 0x110, ROUNDS = 4000 };
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
static uint8_t memory[0x800];
static uint8_t *code;
static size_t resume_at;
static struct { int hit; DWORD kind; uint64_t rip, rax, rdx, rcx; } fault;
static uint64_t seed = 0x243f6a8885a308d3ull;
static uint64_t next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }

static LONG CALLBACK on_fault(EXCEPTION_POINTERS *e) {
  DWORD kind = e->ExceptionRecord->ExceptionCode;
  CONTEXT *x = e->ContextRecord;
  if (kind != EXCEPTION_INT_DIVIDE_BY_ZERO && kind != EXCEPTION_INT_OVERFLOW)
    return EXCEPTION_CONTINUE_SEARCH;
  if (x->Rip < (uint64_t)code || x->Rip >= (uint64_t)code + 0x1000) return EXCEPTION_CONTINUE_SEARCH;
  fault.hit = 1; fault.kind = kind; fault.rip = x->Rip - (uint64_t)code;
  fault.rax = x->Rax; fault.rdx = x->Rdx; fault.rcx = x->Rcx;
  x->Rip = (uint64_t)code + resume_at;
  return EXCEPTION_CONTINUE_EXECUTION;
}

static void native(uint8_t *data) {
  __asm__ volatile("call *%0" : : "r"(code), "S"(data)
    : "rax", "rcx", "rdx", "xmm0", "xmm1", "xmm2", "cc", "memory");
}

/* Edge values at each width, small values, and plain random ones. */
static uint64_t value(void) {
  static const uint64_t edges[] = {0, 1, 2, 0x7f, 0x80, 0xff, 0x7fff, 0x8000, 0xffff, 0x7fffffff,
    0x80000000, 0xffffffff, 0x7fffffffffffffffull, 0x8000000000000000ull, ~0ull, ~1ull,
    0xffffffffffffff80ull, 0xffffffffffff8000ull, 0xffffffff80000000ull};
  uint64_t pick = next() % 8;
  if (pick < 4) return edges[next() % (sizeof edges / sizeof edges[0])];
  if (pick < 6) return (uint64_t)((int64_t)(next() % 64) - 32);
  return next();
}

static int differs(const Case *k, const uint8_t *host, const Cpu *c, char *why, size_t n) {
  const uint8_t *lifted = memory + DATA;
  if (fault.hit) {
    uint64_t at = k->start + k->instruction;
    if (fault.rip != k->instruction) { snprintf(why, n, "host fault elsewhere"); return 1; }
    if (!c->halted) {
      snprintf(why, n, "host divide error, lifted ran on: rax=%llx rdx=%llx",
               (unsigned long long)*(uint64_t *)(lifted + 0x80),
               (unsigned long long)*(uint64_t *)(lifted + 0x88));
      return 1;
    }
    if (c->unsupported_address != at || c->unsupported_class != 4 || c->rip != at) {
      snprintf(why, n, "stopped at %llx class %u", (unsigned long long)c->unsupported_address,
               c->unsupported_class);
      return 1;
    }
    if (c->gpr[0] != fault.rax || c->gpr[2] != fault.rdx || c->gpr[1] != fault.rcx) {
      snprintf(why, n, "at the fault rax=%llx rdx=%llx rcx=%llx, host %llx %llx %llx",
               (unsigned long long)c->gpr[0], (unsigned long long)c->gpr[2],
               (unsigned long long)c->gpr[1], (unsigned long long)fault.rax,
               (unsigned long long)fault.rdx, (unsigned long long)fault.rcx);
      return 1;
    }
    return 0;
  }
  if (c->halted || c->rip != 0xdead) {
    snprintf(why, n, "lifted stopped at %llx, the host did not", (unsigned long long)c->rip);
    return 1;
  }
  for (size_t at = 0x80; at < DATA_BYTES; at += 8) {
    uint64_t got, want; memcpy(&got, lifted + at, 8); memcpy(&want, host + at, 8);
    uint64_t mask = at == 0x98 ? (k->flags ? 0xffff : 0) : ~0ull;
    if ((got ^ want) & mask) {
      snprintf(why, n, "field %zx lifted=%llx host=%llx", at, (unsigned long long)(got & mask),
               (unsigned long long)(want & mask));
      return 1;
    }
  }
  return 0;
}

int main(void) {
  int count = (int)(sizeof cases / sizeof cases[0]), wrong = 0, faults = 0;
  code = VirtualAlloc(0, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
  if (!code || !AddVectoredExceptionHandler(1, on_fault)) return 1;
  for (int i = 0; i < count; i++) {
    const Case *k = &cases[i];
    int bad = 0; char first[256] = "", why[256];
    memcpy(code, k->code, k->length); resume_at = k->resume;
    FlushInstructionCache(GetCurrentProcess(), code, k->length);
    for (int round = 0; round < ROUNDS; round++) {
      uint8_t host[DATA_BYTES]; uint64_t in[3], back = 0xdead; Cpu c = {0};
      memset(host, 0x5a, sizeof host);
      for (int j = 0; j < 3; j++) in[j] = value();
      if (round % 4 == 1) in[1] = 0;                       /* a quotient that usually fits */
      if (round % 4 == 2) in[1] = (int64_t)in[0] < 0 ? ~0ull : 0;
      if (round == 0) { in[0] = 0; in[1] = 1ull << 63; in[2] = ~0ull; } /* -2^127 / -1 */
      memcpy(host, in, sizeof in);
      for (size_t at = 0x20; at < 0x80; at += 8) { uint64_t v = next(); memcpy(host + at, &v, 8); }
      memset(memory, 0, sizeof memory);
      memcpy(memory + DATA, host, sizeof host); memcpy(memory + 0x100, &back, 8);
      memset(&fault, 0, sizeof fault);
      native(host);
      c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof memory;
      c.gpr[4] = 0x100; c.gpr[6] = DATA; c.rflags = 2; c.mxcsr = 0x1f80;
      lx_guest_call(&c, k->lifted);
      faults += fault.hit;
      if (differs(k, host, &c, why, sizeof why) && !bad++)
        snprintf(first, sizeof first, "rax=%llx rdx=%llx rcx=%llx: %.160s",
                 (unsigned long long)in[0], (unsigned long long)in[1], (unsigned long long)in[2], why);
    }
    if (bad) { wrong++; printf("WRONG %-32s %4d/%d %s\n", k->name, bad, ROUNDS, first); }
  }
  printf("cases=%d wrong=%d rounds=%d host-faults=%d\n", count, wrong, ROUNDS, faults);
  return 0;
}
