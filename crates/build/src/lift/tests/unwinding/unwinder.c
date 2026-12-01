/* A small unwinder for the unwinding test's guest code. It is not a title's: it reads clang's
   .eh_frame and LSDA tables, in clang's position-independent encodings only, and walks, cleans up
   and catches as the Itanium ABI says. Anything it does not know is a trap. Types match when they
   are the same object. Each guest thread has its own state, found by its stack. */
#include <stdint.h>
#define LANE ((uint64_t)__builtin_frame_address(0) >> 26 & 15)

typedef struct Context { /* libunwind's order; `rsp` and `rip` are the frame's after its call */
  uint64_t rax, rbx, rcx, rdx, rdi, rsi, rbp, rsp, r8, r9, r10, r11, r12, r13, r14, r15, rip;
} Context;
typedef struct Exception { const void *type; uint64_t handler, pad[2]; uint8_t object[32]; } Exception;
typedef struct Frame { const uint8_t *lsda; uint64_t start; } Frame;
extern const uint8_t eh_frame_start[], eh_frame_end[];
_Noreturn void guest_restore(Context *);

void *memcpy(void *to, const void *from, uint64_t n) {
  void *p = to;
  __asm__ volatile("rep movsb" : "+D"(p), "+S"(from), "+c"(n) : : "memory");
  return to;
}
static const uint8_t numbers[17] = {0, 3, 2, 1, 5, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16};
static uint64_t *reg(Context *c, uint64_t n) { /* a DWARF register */
  if (n > 16) __builtin_trap();
  return (uint64_t *)c + numbers[n];
}
static uint64_t uleb(const uint8_t **p) {
  uint64_t v = 0; int shift = 0; uint8_t b;
  do { b = *(*p)++; v |= (uint64_t)(b & 127) << shift; shift += 7; } while (b & 128);
  return v;
}
static int64_t sleb(const uint8_t **p) {
  int64_t v = 0; int shift = 0; uint8_t b;
  do { b = *(*p)++; v |= (int64_t)(b & 127) << shift; shift += 7; } while (b & 128);
  return b & 64 && shift < 64 ? v | -(1ll << shift) : v;
}
static uint32_t word(const uint8_t *p) { uint32_t v; __builtin_memcpy(&v, p, 4); return v; }
static uint64_t relative(const uint8_t *p) { return (uint64_t)p + (int64_t)(int32_t)word(p); }

typedef struct Rules { uint64_t base, offset; int64_t saved[17]; } Rules; /* 1: not saved */

static void run(const uint8_t *p, const uint8_t *end, uint64_t at, uint64_t stop, int64_t align,
                Rules *rules, const Rules *first) {
  Rules kept[4]; int depth = 0;
  while (p < end && at <= stop) {
    uint8_t op = *p++, low = op & 63;
    switch (op >> 6) {
      case 1: at += low; continue;
      case 2: if (low > 16) __builtin_trap(); rules->saved[low] = (int64_t)uleb(&p) * align; continue;
      case 3: if (low > 16) __builtin_trap(); rules->saved[low] = first ? first->saved[low] : 1; continue;
    }
    switch (op) {
      case 0x00: break;
      case 0x02: at += *p++; break;
      case 0x03: at += p[0] | p[1] << 8; p += 2; break;
      case 0x04: at += word(p); p += 4; break;
      case 0x0a: if (depth == 4) __builtin_trap(); kept[depth++] = *rules; break;
      case 0x0b: if (!depth) __builtin_trap(); *rules = kept[--depth]; break;
      case 0x0c: rules->base = uleb(&p); rules->offset = uleb(&p); break;
      case 0x0d: rules->base = uleb(&p); break;
      case 0x0e: rules->offset = uleb(&p); break;
      case 0x2e: uleb(&p); break;
      default: __builtin_trap();
    }
  }
}

/* The frame's function, and, if `next`, the caller's registers. 0 when nothing covers it. */
static int frame(Context *c, Frame *f, int next) {
  uint64_t ip = c->rip - 1;
  for (const uint8_t *p = eh_frame_start; p < eh_frame_end && word(p);) {
    const uint8_t *end = p + 4 + word(p), *at = p + 8;
    if (!word(p + 4)) { p = end; continue; } /* a CIE */
    const uint8_t *cie = p + 4 - word(p + 4), *q = cie + 9, *cie_end = cie + 4 + word(cie);
    uint64_t start = relative(at), size = word(at + 4);
    if (ip < start || ip - start >= size) { p = end; continue; }
    const uint8_t *text = q;
    while (*q++) {}
    uint64_t code = uleb(&q);
    int64_t align = sleb(&q);
    uleb(&q);
    if (text[0] != 'z' || code != 1) __builtin_trap();
    uint64_t length = uleb(&q);
    const uint8_t *program = q + length;
    int has_lsda = 0;
    for (text++; *text; text++) has_lsda |= *text == 'L';
    at += 8;
    uint64_t extra = uleb(&at);
    f->start = start;
    f->lsda = has_lsda && word(at) ? (const uint8_t *)relative(at) : 0;
    at += extra;
    if (!next) return 1;
    Rules rules = {7, 8, {0}}, first;
    for (int i = 0; i < 17; i++) rules.saved[i] = 1;
    run(program, cie_end, 0, 0, align, &rules, 0);
    first = rules;
    run(at, end, start, ip, align, &rules, &first);
    uint64_t cfa = *reg(c, rules.base) + rules.offset;
    for (int i = 0; i < 17; i++)
      if (rules.saved[i] != 1) *reg(c, (uint64_t)i) = *(uint64_t *)(cfa + (uint64_t)rules.saved[i]);
    c->rsp = cfa;
    return 1;
  }
  return 0;
}

/* The frame's landing pad, or 0. `selector` is the type that catches, or 0 for a cleanup. */
static uint64_t pad(const Context *c, const Frame *f, const void *type, int64_t *selector) {
  const uint8_t *p = f->lsda, *types = 0;
  uint64_t ip = c->rip - 1 - f->start;
  *selector = 0;
  if (!p) return 0;
  if (*p++ != 0xff) __builtin_trap();
  if (*p++ != 0xff) { uint64_t n = uleb(&p); types = p + n; }
  if (*p++ != 1) __builtin_trap();
  uint64_t length = uleb(&p);
  const uint8_t *actions = p + length;
  while (p < actions) {
    uint64_t start = uleb(&p), size = uleb(&p), target = uleb(&p), action = uleb(&p);
    if (ip < start || ip - start >= size) continue;
    if (!target) return 0;
    for (const uint8_t *a = action ? actions + action - 1 : 0; a;) {
      int64_t filter = sleb(&a);
      const uint8_t *link = a;
      int64_t next = sleb(&a);
      if (filter < 0) __builtin_trap();
      if (filter) {
        const uint8_t *entry = types - filter * 4;
        const void *caught = word(entry) ? *(const void **)relative(entry) : 0;
        if (!caught || caught == type) { *selector = filter; return f->start + target; }
      }
      a = next ? link + next : 0;
    }
    return f->start + target;
  }
  __builtin_trap(); /* the ABI calls terminate here */
}

__attribute__((noinline)) _Noreturn void guest_terminate(void) { __builtin_trap(); }

/* The second phase, from the frame `c` is in: the next cleanup, or the handler. */
static _Noreturn void unwind(Context *c, Exception *e) {
  Frame f; int64_t selector;
  while (frame(c, &f, 0)) {
    uint64_t target = pad(c, &f, e->type, &selector);
    if (target) {
      if (selector && c->rsp != e->handler) __builtin_trap();
      c->rax = (uint64_t)e; c->rdx = (uint64_t)selector; c->rip = target;
      guest_restore(c);
    }
    frame(c, &f, 1);
  }
  __builtin_trap();
}
static _Noreturn void raise(Context *c, Exception *e) {
  Context at = *c; Frame f; int64_t selector = 0;
  for (;; frame(&at, &f, 1)) {
    if (!frame(&at, &f, 0)) guest_terminate();
    if (pad(&at, &f, e->type, &selector) && selector) break;
  }
  e->handler = at.rsp;
  unwind(c, e);
}

static struct { Exception pool[16], *caught[16]; unsigned used, depth; } threads[16];
void *__cxa_allocate_exception(uint64_t size) {
  if (size > 32) __builtin_trap();
  return threads[LANE].pool[threads[LANE].used++ % 16].object;
}
void *__cxa_begin_catch(Exception *e) {
  if (threads[LANE].depth == 16) __builtin_trap();
  threads[LANE].caught[threads[LANE].depth++] = e;
  return e->object;
}
void __cxa_end_catch(void) { if (!threads[LANE].depth--) __builtin_trap(); }
_Noreturn void guest_throw(void *object, const void *type, void *destroy, Context *c) {
  (void)destroy;
  Exception *e = (Exception *)((uint8_t *)object - __builtin_offsetof(Exception, object));
  e->type = type;
  raise(c, e);
}
_Noreturn void guest_rethrow(void *a, void *b, void *d, Context *c) {
  (void)a; (void)b; (void)d;
  if (!threads[LANE].depth) guest_terminate();
  raise(c, threads[LANE].caught[threads[LANE].depth - 1]);
}
_Noreturn void guest_resume(Exception *e, void *a, void *b, Context *c) {
  (void)a; (void)b; unwind(c, e);
}
void __gxx_personality_v0(void) { __builtin_trap(); } /* `pad` does its work */
_Noreturn void _ZSt9terminatev(void) { guest_terminate(); }
const void *const _ZTIi[2] = {0, 0}, *const _ZTIl[2] = {0, 0};

/* Each saves the caller's frame and calls its C part. The 16 bytes above what it saves are where
   `guest_restore` writes when it goes back into the caller itself. */
#define ENTRY(name, part) __asm__(".text\n.globl " #name "\n.type " #name ",@function\n" #name ":\n" \
  "sub $152,%rsp\nmov %rax,(%rsp)\nmov %rbx,8(%rsp)\nmov %rdi,32(%rsp)\nmov %rbp,48(%rsp)\n" \
  "lea 160(%rsp),%rax\nmov %rax,56(%rsp)\nmov %r12,96(%rsp)\nmov %r13,104(%rsp)\n" \
  "mov %r14,112(%rsp)\nmov %r15,120(%rsp)\nmov 152(%rsp),%rax\nmov %rax,128(%rsp)\n" \
  "mov %rsp,%rcx\nand $-16,%rsp\ncall " #part "\nud2\n.size " #name ",.-" #name "\n");
ENTRY(__cxa_throw, guest_throw)
ENTRY(__cxa_rethrow, guest_rethrow)
ENTRY(_Unwind_Resume, guest_resume)
/* libunwind's jump into a frame: rdi and rip go just below the new stack pointer, every register
   is loaded, and then `pop rdi; ret`. */
__asm__(".globl guest_restore\n.type guest_restore,@function\nguest_restore:\n"
  "mov 56(%rdi),%rax\nsub $16,%rax\nmov %rax,56(%rdi)\nmov 32(%rdi),%rbx\nmov %rbx,(%rax)\n"
  "mov 128(%rdi),%rbx\nmov %rbx,8(%rax)\nmov (%rdi),%rax\nmov 8(%rdi),%rbx\nmov 16(%rdi),%rcx\n"
  "mov 24(%rdi),%rdx\nmov 40(%rdi),%rsi\nmov 48(%rdi),%rbp\nmov 64(%rdi),%r8\nmov 72(%rdi),%r9\n"
  "mov 80(%rdi),%r10\nmov 88(%rdi),%r11\nmov 96(%rdi),%r12\nmov 104(%rdi),%r13\n"
  "mov 112(%rdi),%r14\nmov 120(%rdi),%r15\nmov 56(%rdi),%rsp\npop %rdi\nret\n"
  ".size guest_restore,.-guest_restore\n");
