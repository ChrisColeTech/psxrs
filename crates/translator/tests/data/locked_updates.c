/* Threads run one lifted locked instruction on the same memory (locked_updates.rs). An update
   that another thread's overwrites shows in the final value. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>

enum { UP, DOWN, TOGGLE, SWAP, REPLACE, REPLACE16 };
typedef struct Case {
  const char *name; void (*lifted)(Cpu *); int kind, bytes; uint64_t end;
} Case;
#include "locked_cases.h"

enum { THREADS = 4, COUNT = 300001, AT = 0x40 }; /* odd, so a toggled bit ends set */
static __declspec(align(64)) uint8_t memory[0x100];
static const Case *current;
/* A case has no `ret`: it is done when it reaches its end. */
void lx_dispatch(Cpu *c) { if (c->rip != current->end) lx_unsupported(c, c->rip, 6); }
static HANDLE start;
static uint64_t held[THREADS];
static volatile LONG stopped;

static DWORD WINAPI work(void *argument) {
  uint64_t me = (uint64_t)(uintptr_t)argument;
  int kind = current->kind;
  Cpu *c = _aligned_malloc(sizeof *c, 64);
  memset(c, 0, sizeof *c);
  c->memory_base = (uint64_t)(uintptr_t)memory; c->memory_size = sizeof memory;
  c->gpr[14] = AT; c->rflags = 0x202; held[me] = me + 1;
  WaitForSingleObject(start, INFINITE);
  for (int done = 0; done < COUNT && !c->halted;) {
    c->gpr[1] = kind == TOGGLE ? (current->bytes < 0 ? me : 1ull << me) : kind == SWAP ? held[me] : 1;
    if (kind >= REPLACE) { /* one more than the value last seen, as a program's loop does */
      uint64_t low = c->gpr[0], high = c->gpr[2];
      if (kind == REPLACE) c->gpr[1] = low + 1;
      else { c->gpr[3] = low + 1; c->gpr[1] = high + 3; }
    }
    current->lifted(c);
    if (kind == SWAP) held[me] = c->gpr[1];
    if (kind < REPLACE || (c->rflags & LX_ZF)) done++;
  }
  if (c->halted) InterlockedIncrement(&stopped);
  _aligned_free(c);
  return 0;
}

int main(void) {
  int count = (int)(sizeof cases / sizeof *cases), wrong = 0;
  start = CreateEventA(0, TRUE, FALSE, 0);
  for (int i = 0; i < count; i++) {
    HANDLE threads[THREADS];
    uint64_t total = (uint64_t)THREADS * COUNT, want, got, high;
    current = &cases[i]; memset(memory, 0, sizeof memory); ResetEvent(start);
    for (uintptr_t t = 0; t < THREADS; t++) threads[t] = CreateThread(0, 0, work, (void *)t, 0, 0);
    SetEvent(start);
    WaitForMultipleObjects(THREADS, threads, TRUE, INFINITE);
    for (int t = 0; t < THREADS; t++) CloseHandle(threads[t]);
    memcpy(&got, memory + AT, 8); memcpy(&high, memory + AT + 8, 8);
    uint64_t mask = lx_mask(current->bytes > 0 ? current->bytes * 8 : 32);
    want = (current->kind == DOWN ? 0 - total : total) & mask;
    if (current->kind == TOGGLE) want = (1 << THREADS) - 1;
    if (current->kind == SWAP) { /* every value put in is still somewhere, once */
      uint64_t sum = got;
      for (int t = 0; t < THREADS; t++) sum += held[t];
      got = sum; want = THREADS * (THREADS + 1) / 2;
    }
    int bad = got != want || (current->kind == REPLACE16 && high != total * 3);
    wrong += bad;
    if (bad) printf("WRONG %-24s got %llx want %llx\n", current->name, (unsigned long long)got,
                    (unsigned long long)want);
  }
  printf("cases=%d wrong=%d stopped=%ld\n", count, wrong, (long)stopped);
  return 0;
}
