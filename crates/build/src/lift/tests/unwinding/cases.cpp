// The unwinding test's guest program, compiled for the System V ABI with real Itanium tables.
// Each case folds what it sees, in order, into its thread's `seen`; the host CPU and the lifted
// code must agree. The cases from 32 on must stop by name.
typedef unsigned long u64;
#define NOINLINE __attribute__((noinline))
#define LANE ((u64)__builtin_frame_address(0) >> 26 & 15)
extern "C" {
typedef struct { u64 words[8]; } Jump;
int guest_setjmp(Jump *) __attribute__((returns_twice));
__attribute__((noreturn)) void guest_longjmp(Jump *, int);
__attribute__((noreturn)) void guest_fly(Jump *, int);     // a longjmp that ends in `jmp *%rcx`
void guest_leave(Jump *, int);                             // a jump to guest_longjmp
u64 guest_on_stack(u64 (*)(u64), void *top, u64);          // calls it on another stack
u64 guest_push_ret(u64 (*)(u64), u64);                     // `push rax; ret` as a jump
u64 guest_low(u64 rounds);                                 // setjmp with rsp lower than later
u64 guest_skip(void);                                      // changes its own return address
void guest_switch(void *top, u64 (*)(u64));                // another stack, for good
}
static volatile u64 all_seen[16];
static NOINLINE void note(u64 value) {
  all_seen[LANE] = (all_seen[LANE] ^ value) * 1099511628211ul;
}
struct Guard { u64 id; ~Guard() { note(id); } };

static NOINLINE void fall(u64 depth, int kind) {
  if (depth == 0) {
    if (kind == 0) throw 5;
    if (kind == 1) throw 7l;
    note(99);
    return;
  }
  Guard guard{depth};
  fall(depth - 1, kind);
  note(depth + 1000);
}
static NOINLINE void same_frame(u64 n) { // the pad is just after the call to __cxa_throw
  try { if (n) throw (int)n; note(1); } catch (int value) { note(value + 2); }
}
static NOINLINE void across(u64 depth, int kind) {
  try { Guard guard{77}; fall(depth, kind); note(3); }
  catch (int value) { note(value + 4); } catch (...) { note(5); }
}
static NOINLINE void wrong_type_first(u64 depth) {
  try {
    try { fall(depth, 0); } catch (long) { note(6); }
    note(7);
  } catch (int value) { note(value + 8); }
}
static NOINLINE void rethrows(u64 depth) {
  try {
    Guard outer{11};
    try { Guard inner{12}; fall(depth, 0); } catch (int value) { note(value); throw; }
  } catch (int value) { note(value + 9); }
}
static NOINLINE void throws_again(u64 depth) {
  try {
    try { fall(depth, 0); } catch (int value) { Guard guard{13}; note(value); fall(2, 1); }
  } catch (long value) { note(value + 10); }
}
static NOINLINE u64 recursive(u64 depth) { // the same function catches in every other frame
  Guard guard{depth + 200};
  if (depth == 0) throw 3;
  if (depth % 2) return recursive(depth - 1) + 1;
  try { return recursive(depth - 1) + 2; } catch (int value) {
    note(depth + value);
    if (depth > 2) return depth;
    throw value + 1;
  }
}

// The call to `fails` has no pad, and the pad for the recursive call is just after it. The frame
// that calls it is not the one the pad is for: that is an older one of the same function, so `rip`
// alone looks like a normal return from `fails`.
__attribute__((noinline, noreturn)) static void fails(u64 value) { throw (int)value; }
static NOINLINE u64 older_frame(u64 depth) {
  if (depth == 0) fails(5);
  try { return older_frame(depth - 1) + 1; } catch (int value) {
    note(depth * 100 + value);
    return depth * 1000;
  }
}

static NOINLINE void leap(Jump *jump, u64 depth, int value) {
  if (depth == 0) guest_longjmp(jump, value);
  leap(jump, depth - 1, value);
  note(123);
}
static NOINLINE void leap_tail(Jump *jump, int value) { // reached by a jump, not a call
  note(14); __attribute__((musttail)) return guest_leave(jump, value);
}
static NOINLINE u64 set_and_leap(u64 depth, u64 rounds) {
  Jump jump;
  volatile u64 round = 0, sum = 0;
  int value = guest_setjmp(&jump);
  note(value);
  sum = sum + value;
  round = round + 1;
  if (round > rounds) return sum;
  if (depth) leap(&jump, depth - 1, (int)round);
  guest_longjmp(&jump, (int)round);
}
static NOINLINE u64 set_and_tail(u64 rounds) {
  Jump jump;
  volatile u64 round = 0;
  int value = guest_setjmp(&jump);
  note(value + 50);
  fall(0, 2); // it calls again after each landing
  round = round + 1;
  if (round <= rounds) leap_tail(&jump, (int)round);
  return round;
}
static NOINLINE u64 set_and_fly(u64 rounds) { // the last transfer is a jump
  Jump jump;
  volatile u64 round = 0;
  note(guest_setjmp(&jump) + 60);
  round = round + 1;
  if (round <= rounds) guest_fly(&jump, (int)round);
  return round;
}
static NOINLINE u64 plain(u64 n) { return n < 2 ? n : plain(n - 1) + plain(n - 2); }
static NOINLINE u64 catches(u64 n) { across(n, 0); return n; }
static u64 (*volatile pointer)(u64) = plain;
__attribute__((aligned(64))) static char other_stack[16][0x4000];
static Jump stale;

extern "C" u64 guest_case(u64 number, u64 n) {
  all_seen[LANE] = 14695981039346656037ul;
  void *other = other_stack[LANE] + sizeof other_stack[0];
  u64 result = 0;
  switch (number) {
    case 0: same_frame(n); break;
    case 1: across(n, 0); break;
    case 2: across(n, 1); break;
    case 3: across(n, 2); break;
    case 4: wrong_type_first(3); break;
    case 5: rethrows(3); break;
    case 6: throws_again(3); break;
    case 7: try { result = recursive(9); } catch (int value) { result = value; } break;
    case 8: for (u64 i = 0; i < n; i++) { across(i % 5, i % 3); same_frame(i); } break;
    case 9: result = set_and_leap(n, 3); break;
    case 10: result = set_and_leap(3, n); break;
    case 11: result = set_and_tail(n); break;
    case 12: result = pointer(12); break;
    case 13: result = guest_on_stack(plain, other, 12); break; // returns there and back here
    case 14: result = guest_push_ret(plain, 12); break;
    case 15: result = guest_low(n); break;
    case 16: result = set_and_fly(n); break;
    case 17: result = older_frame(n); break;
    case 32: fall(2, 0); break; // nothing catches it: the guest's terminate
    case 33: return guest_setjmp(&stale); // the caller is the host
    case 34: guest_longjmp(&stale, 1);
    case 35: guest_switch(other, plain); break;
    case 36: result = guest_on_stack(catches, other, 2); break;
    case 37: result = guest_skip(); break;
  }
  note(result);
  return all_seen[LANE];
}

#define FUNCTION(name, code) __asm__(".text\n.globl " #name "\n.type " #name ",@function\n" #name \
  ":\n" code "\n.size " #name ",.-" #name "\n")
// The return address, rbx, rsp, rbp and r12 to r15. longjmp ends in a `ret`, after it writes the
// return address back at the new stack pointer.
FUNCTION(guest_setjmp, "mov (%rsp),%rdx\nmov %rdx,(%rdi)\nmov %rbx,8(%rdi)\nmov %rsp,16(%rdi)\n"
  "mov %rbp,24(%rdi)\nmov %r12,32(%rdi)\nmov %r13,40(%rdi)\nmov %r14,48(%rdi)\n"
  "mov %r15,56(%rdi)\nxor %eax,%eax\nret");
FUNCTION(guest_longjmp, "mov %rdi,%rdx\nmov %esi,%eax\ntest %eax,%eax\njne 1f\ninc %eax\n"
  "1: mov (%rdx),%rcx\nmov 8(%rdx),%rbx\nmov 16(%rdx),%rsp\nmov 24(%rdx),%rbp\n"
  "mov 32(%rdx),%r12\nmov 40(%rdx),%r13\nmov 48(%rdx),%r14\nmov 56(%rdx),%r15\n"
  "mov %rcx,(%rsp)\nret");
FUNCTION(guest_fly, "mov %esi,%eax\nmov (%rdi),%rcx\nmov 8(%rdi),%rbx\nmov 16(%rdi),%rsp\n"
  "mov 24(%rdi),%rbp\nmov 32(%rdi),%r12\nmov 40(%rdi),%r13\nmov 48(%rdi),%r14\n"
  "mov 56(%rdi),%r15\nadd $8,%rsp\njmp *%rcx");
FUNCTION(guest_leave, "jmp guest_longjmp");
FUNCTION(guest_on_stack, "push %rbp\nmov %rsp,%rbp\nmov %rsi,%rsp\nmov %rdi,%rax\n"
  "mov %rdx,%rdi\ncall *%rax\nmov %rbp,%rsp\npop %rbp\nret");
FUNCTION(guest_push_ret, "mov %rdi,%rax\nmov %rsi,%rdi\npush %rax\nret");
FUNCTION(guest_low, "push %rbx\nsub $96,%rsp\nmov %rdi,80(%rsp)\nmovq $0,72(%rsp)\n"
  "mov %rsp,%rdi\nsub $16,%rsp\ncall guest_setjmp\nadd $16,%rsp\nincq 72(%rsp)\n"
  "mov 72(%rsp),%rax\ncmp 80(%rsp),%rax\nja 1f\nmov %rsp,%rdi\nmov $1,%esi\n"
  "call guest_longjmp\nud2\n1: add $96,%rsp\npop %rbx\nret");
FUNCTION(guest_skip, "addq $2,(%rsp)\nmov $9,%eax\nret");
FUNCTION(guest_switch, "mov %rdi,%rsp\nmov $9,%edi\nsub $8,%rsp\npush %rsi\nret");
