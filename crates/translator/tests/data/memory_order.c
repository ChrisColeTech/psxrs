/* One thread runs a lifted case while another reads or writes the same memory as another guest
   thread would (memory_order.rs). The host side uses volatile accesses, which are plain x86 moves
   in program order. A case that never ends is counted as stuck, and the process leaves it running
   when it exits. */
#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>

enum { SPIN, CLEAR, HANDSHAKE, PUBLISH, OBSERVE, MASKED };
typedef struct Case { const char *name; void (*lifted)(Cpu *); int kind, stack; } Case;
#include "memory_cases.h"

enum { AT = 0x400, DATA = 0x40, ROUNDS = 3000000, WAIT = 2000 };
static _Alignas(64) uint8_t memory[0x1000];
static const Case *current;
static volatile LONG running, wrong_seen;
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
int lx_return(Cpu *c, uint64_t slot, uint64_t back, uint64_t site) { /* every call returns */
  (void)slot; (void)back; lx_unsupported(c, site, 8); return 1;
}
static volatile uint32_t *word(uint32_t at) { return (volatile uint32_t *)(memory + AT + at); }

static DWORD WINAPI lifted_side(void *argument) {
  Cpu *c = _aligned_malloc(sizeof *c, 64);
  (void)argument;
  memset(c, 0, sizeof *c);
  c->memory_base = (uint64_t)(uintptr_t)memory; c->memory_size = sizeof memory;
  c->mxcsr = 0x1f80; c->x87.control = 0x37f; c->x87.tag = 0xffff; c->rflags = 0x202;
  c->gpr[4] = current->stack ? AT - 8 : 0xf00;
  c->gpr[6] = AT + 0x80; c->gpr[7] = c->gpr[2] = AT;
  if (current->kind <= HANDSHAKE) current->lifted(c);
  else if (current->kind == MASKED) {
    uint32_t mask[8] = {0x80000000u}, value[8] = {7, 7, 7, 7, 7, 7, 7, 7};
    memcpy(c->ymm[1].bytes, mask, 32); memcpy(c->ymm[0].bytes, value, 32);
    for (int i = 0; i < ROUNDS; i++) { c->gpr[4] = 0xf00; current->lifted(c); }
  } else for (uint32_t i = 1; i <= ROUNDS; i++) {
    c->gpr[4] = 0xf00;
    if (current->kind == PUBLISH) { c->gpr[0] = 2 * i - 1; c->gpr[1] = i; c->gpr[2] = 2 * i; }
    else { c->gpr[1] = 0; c->gpr[2] = UINT32_MAX; }
    current->lifted(c);
    /* The second read of the data follows the flag's, so it is at least as new. */
    if (current->kind == OBSERVE && (uint32_t)c->gpr[2] < (uint32_t)c->gpr[1])
      InterlockedIncrement(&wrong_seen);
  }
  if (c->halted) InterlockedIncrement(&wrong_seen);
  InterlockedExchange(&running, 0);
  return 0;
}

static void host_side(void) {
  uint32_t i = 0;
  ULONGLONG end = GetTickCount64() + WAIT;
  switch (current->kind) {
  case SPIN: Sleep(50); *word(0) = 1; break;
  case CLEAR: Sleep(50); *word(0) = 0; break;
  case HANDSHAKE: /* the 1 must be seen before the lifted side can be let go */
    while (*word(0) != 1 && GetTickCount64() < end) _mm_pause();
    if (*word(0) == 1) *word(DATA) = 1;
    break;
  case PUBLISH:
    while (running) {
      uint32_t flag = *word(0), data = *word(DATA);
      if (flag && data < 2 * flag - 1) InterlockedIncrement(&wrong_seen);
    }
    break;
  case OBSERVE: while (running) { i++; *word(DATA) = i; *word(0) = i; } break;
  default: /* lane 1 is not selected, and only this thread writes it */
    while (running) {
      *word(4) = ++i;
      for (int k = 0; k < 20; k++) if (*word(4) != i) { InterlockedIncrement(&wrong_seen); break; }
    }
  }
}

int main(void) {
  int count = (int)(sizeof cases / sizeof *cases), wrong = 0, stuck = 0;
  for (int i = 0; i < count; i++) {
    current = &cases[i]; memset(memory, 0, sizeof memory); wrong_seen = 0; running = 1;
    if (current->kind == CLEAR) *word(0) = 1;
    HANDLE thread = CreateThread(0, 0, lifted_side, 0, 0, 0);
    host_side();
    int late = WaitForSingleObject(thread, WAIT) != WAIT_OBJECT_0;
    printf("%-10s %s seen=%ld\n", current->name,
           late ? "STUCK" : wrong_seen ? "WRONG" : "ok", (long)wrong_seen);
    fflush(stdout);
    wrong += !late && wrong_seen; stuck += late;
    if (late) { /* the next case must not share its memory with the stuck thread */
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
      TerminateThread(thread, 1);
#pragma clang diagnostic pop
      WaitForSingleObject(thread, WAIT);
    }
    CloseHandle(thread);
  }
  printf("cases=%d wrong=%d stuck=%d\n", count, wrong, stuck);
  fflush(stdout);
  ExitProcess(0);
}
