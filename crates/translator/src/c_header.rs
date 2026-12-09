pub const HEADER: &str = r#"
#if defined(LX_NATIVE_X86)
#define LX_FMA_FUNCTION __attribute__((target("fma")))
#else
#define LX_FMA_FUNCTION
#endif
#include <stdio.h>
#include <stdlib.h>

/* `LX_TAIL return f(c);` replaces this function with f: a jump, after its host stack is given
   back. clang makes it one or reports an error, at any optimisation level. f must have this
   function's signature, and nothing may still point to a local. The calls around MXCSR use their
   locals' addresses only before the jump. WebAssembly has the jump only with -mtail-call; without
   it the call is an ordinary one, and a long enough loop of jumps can overflow the host stack. */
#if defined(__wasm__) && !defined(__wasm_tail_call__)
#define LX_TAIL
#else
#define LX_TAIL __attribute__((musttail))
#endif

#if defined(_MSC_VER)
#define LX_ALIGN32 __declspec(align(32))
#else
#define LX_ALIGN32 __attribute__((aligned(32)))
#endif

typedef struct LX_ALIGN32 Ymm { uint8_t bytes[32]; } Ymm;
typedef struct X87Register {
  uint64_t significand; uint16_t exponent_sign; uint8_t reserved[6];
} X87Register;
typedef struct X87State {
  X87Register registers[8];
  uint16_t control, status, tag, opcode;
  uint64_t instruction_pointer, data_pointer;
  uint32_t mmx_active, reserved;
} X87State;

typedef struct Cpu {
  uint64_t gpr[16], rip, rflags, memory_base, memory_size, stack_base, stack_size;
  uint64_t unsupported_address;
  uint32_t unsupported_class, halted;
  Ymm ymm[16];
  uint32_t mxcsr, vector_reserved;
  X87State x87;
  uint64_t resume_owner, resume_pc, frame_generation, signal_mask;
  uint32_t unwind_status, control_reserved;
  uint64_t fs_base, boundary_address, boundary_callsite;
  uint32_t boundary_hit, dispatch_kind;
  uint64_t dispatch_source, return_slot;
  uint64_t left_slot, left_back, left_site; /* the newest call the guest left (c_unwind.rs) */
} Cpu;
_Static_assert(offsetof(Cpu,ymm)==192,"Cpu.ymm ABI");
_Static_assert(offsetof(Cpu,mxcsr)==704,"Cpu.mxcsr ABI");
_Static_assert(offsetof(Cpu,resume_owner)==872,"Cpu.resume_owner ABI");
typedef void (*GuestFn)(Cpu *);
enum { LX_CF=1, LX_PF=4, LX_AF=16, LX_ZF=64, LX_SF=128, LX_OF=2048 };
enum { LX_ADD, LX_SUB, LX_LOGIC, LX_SHIFT, LX_ROTATE, LX_MUL, LX_SCAN, LX_COUNT, LX_BIT };
enum { LX_O, LX_NO, LX_B, LX_AE, LX_E, LX_NE, LX_BE, LX_A, LX_S, LX_NS,
       LX_P, LX_NP, LX_L, LX_GE, LX_LE, LX_G };
typedef struct LazyFlags {
  uint64_t old, left, right, result, defined;
  uint32_t width, kind;
} LazyFlags;
static inline uint64_t lx_materialize(const LazyFlags *f);

static inline uint64_t lx_mask(uint32_t w) {
  return w == 64 ? UINT64_MAX : ((1ull << w) - 1);
}
static inline uint64_t lx_parity(uint64_t v) {
  v ^= v >> 4; return ((0x9669u >> (v & 15)) & 1) ? LX_PF : 0;
}
static inline void lx_flags(LazyFlags *f, uint32_t kind, uint32_t width,
                            uint64_t a, uint64_t b, uint64_t r, uint64_t defined) {
  f->old=lx_materialize(f);
  f->kind=kind; f->width=width; f->left=a; f->right=b; f->result=r; f->defined=defined;
}
/* The earlier flags are dead after this instruction (`flag_live.rs`): `old` keeps only its
   other bits (the direction flag) current. */
static inline void lx_flags_new(LazyFlags *f, uint32_t kind, uint32_t width,
                                uint64_t a, uint64_t b, uint64_t r, uint64_t defined) {
  f->kind=kind; f->width=width; f->left=a; f->right=b; f->result=r; f->defined=defined;
}
/* No flag this instruction sets is read. */
static inline void lx_flags_none(LazyFlags *f, uint32_t kind, uint32_t width,
                                 uint64_t a, uint64_t b, uint64_t r, uint64_t defined) {
  (void)f; (void)kind; (void)width; (void)a; (void)b; (void)r; (void)defined;
}
static inline uint64_t lx_materialize(const LazyFlags *f) {
  uint64_t m=lx_mask(f->width), a=f->left&m, b=f->right&m, r=f->result&m;
  uint64_t sign=1ull<<(f->width-1), n=(r&sign)?LX_SF:0, z=r?0:LX_ZF;
  uint64_t out=n|z|lx_parity(r);
  if (f->kind==LX_ADD) out|=((__uint128_t)a+b>m)?LX_CF:0,
    out|=((~(a^b)&(a^r)&sign)?LX_OF:0), out|=((a^b^r)&16)?LX_AF:0;
  if (f->kind==LX_SUB) out|=(a<b)?LX_CF:0,
    out|=(((a^b)&(a^r)&sign)?LX_OF:0), out|=((a^b^r)&16)?LX_AF:0;
  if (f->kind==LX_SHIFT || f->kind==LX_ROTATE || f->kind==LX_MUL ||
      f->kind==LX_SCAN || f->kind==LX_COUNT || f->kind==LX_BIT) out|=f->right;
  return (f->old&~f->defined)|(out&f->defined)|2;
}
/* CF, OF and AF of an addition or subtraction with a carry in, read from the top bits of all
   three masked values. They are worked out here, not in lx_materialize: every function inlines
   that, and stops when it grows. */
static inline uint64_t lx_carry_bits(int sub,uint64_t a,uint64_t b,uint64_t r,uint32_t w) {
  uint64_t sign=1ull<<(w-1), x=sub?~a:a;
  uint64_t carry=sub?((x&b)|((x|b)&r)):((a&b)|((a|b)&~r));
  uint64_t over=(sub?(a^b):~(a^b))&(a^r);
  return ((carry&sign)?LX_CF:0)|((over&sign)?LX_OF:0)|(((a^b^r)&16)?LX_AF:0);
}
static inline int lx_cond(const LazyFlags *f, int cc) {
  uint64_t q=lx_materialize(f); int c=q&LX_CF, p=q&LX_PF, z=q&LX_ZF;
  int s=(q&LX_SF)!=0, o=(q&LX_OF)!=0; /* compared with each other, so 0 or 1 */
  switch(cc) { case LX_O:return o; case LX_NO:return !o; case LX_B:return c;
  case LX_AE:return !c; case LX_E:return z; case LX_NE:return !z;
  case LX_BE:return c||z; case LX_A:return !c&&!z; case LX_S:return s;
  case LX_NS:return !s; case LX_P:return p; case LX_NP:return !p;
  case LX_L:return s!=o; case LX_GE:return s==o; case LX_LE:return z||s!=o;
  default:return !z&&s==o; }
}
static inline int lx_range(Cpu *c, uint64_t a, uint32_t n) {
  if (LX_OUTSIDE(c,a,n)) { c->unsupported_address=a;
    c->unsupported_class=5; c->halted=1; return 0; } return 1;
}
static inline uint64_t lx_load(Cpu *c, uint64_t a, uint32_t n) {
  return lx_range(c,a,n) ? lx_guest_get(LX_MEMORY_BASE(c)+a,n) : 0;
}
/* **Diagnostic, opt-in.** With `PSXRS_DIAG_WATCH=<hex>` every guest store that covers the
   watched address prints its value, size, and the last guest call site (`rip`), naming a
   pointer's writer (`docs/waves/M7.md` §20). Nothing prints without the variable. */
static uint64_t lx_watch_address; static int lx_watch_ready;
static inline int lx_watched(uint64_t a, uint32_t n) {
  if(!lx_watch_ready) {
    const char *v=getenv("PSXRS_DIAG_WATCH");
    lx_watch_address=v?strtoull(v,0,16):~0ull; lx_watch_ready=1; }
  return lx_watch_address!=~0ull && a<lx_watch_address+8 && lx_watch_address<a+n;
}
static inline void lx_store(Cpu *c, uint64_t a, uint32_t n, uint64_t v) {
  if (lx_range(c,a,n)) {
    if (lx_watched(a,n)) {
      fprintf(stderr,"lift watch store at=%llx n=%u value=%llx rip=%llx rsp=%llx\n",
        (unsigned long long)a,n,(unsigned long long)v,(unsigned long long)c->rip,
        (unsigned long long)c->gpr[4]);
      fflush(stderr);
    }
    lx_guest_put(LX_MEMORY_BASE(c)+a,n,v);
  }
}
/* Stores `value` if memory still holds `*seen`, in one atomic step; if not, reads what it holds
   into `*seen` and returns 0. A bad address has stopped the run, so the caller's loop must end. */
static inline int lx_cas(Cpu *c,uint64_t a,uint32_t n,uint64_t *seen,uint64_t value) {
  if (!lx_range(c,a,n)) return 1;
  void *p=(void*)(uintptr_t)(LX_MEMORY_BASE(c)+a); uint8_t same;
#if defined(LX_NATIVE_X86) /* the instruction itself: the address may be unaligned */
#define LX_CAS(T,M) {T e=(T)*seen;__asm__ volatile("lock cmpxchg %3,%1\n\tsete %0" \
    :"=q"(same),"+m"(*(M*)p),"+a"(e):"r"((T)value):"cc","memory");*seen=e;}
#else
  /* One atomic granule is 16 bytes here: an operand spanning two has no host form (class 11). */
  if (((uintptr_t)p&15)+n>16) {
    c->unsupported_address=a; c->unsupported_class=11; c->halted=1; return 1;
  }
#define LX_CAS(T,M) {T e=(T)*seen;same=__atomic_compare_exchange_n((T*)p,&e,(T)value,0, \
    __ATOMIC_SEQ_CST,__ATOMIC_SEQ_CST);*seen=e;}
#endif
  if (n==1) LX_CAS(uint8_t,lx_any1) else if (n==2) LX_CAS(uint16_t,lx_any2)
  else if (n==4) LX_CAS(uint32_t,lx_any4) else LX_CAS(uint64_t,lx_any8)
#undef LX_CAS
  return same;
}
static inline int lx_cas16(Cpu *c,uint64_t a,uint64_t *low,uint64_t *high,uint64_t new_low,
                           uint64_t new_high) {
  if (!lx_range(c,a,16)) return 0;
#if defined(LX_NATIVE_X86)
  uint8_t same; __asm__ volatile("lock cmpxchg16b %1\n\tsete %0"
    :"=q"(same),"+m"(*(unsigned __int128*)(uintptr_t)(LX_MEMORY_BASE(c)+a)),"+a"(*low),"+d"(*high)
    :"b"(new_low),"c"(new_high):"cc","memory");
  return same;
#else
  if (((uintptr_t)(LX_MEMORY_BASE(c)+a))&15) {
    c->unsupported_address=a; c->unsupported_class=11; c->halted=1; return 0;
  }
  unsigned __int128 expected=((unsigned __int128)*high<<64)|*low;
  unsigned __int128 wanted=((unsigned __int128)new_high<<64)|new_low;
  int same=__atomic_compare_exchange_n((unsigned __int128*)(uintptr_t)(LX_MEMORY_BASE(c)+a),
    &expected,wanted,0,__ATOMIC_SEQ_CST,__ATOMIC_SEQ_CST);
  if(!same){*low=(uint64_t)expected;*high=(uint64_t)(expected>>64);}
  return same;
#endif
}
/* A host import returns like a guest function: pop the return address its caller pushed. */
static inline void lx_import_return(Cpu *c) {
  uint64_t rsp=c->gpr[4]; c->rip=lx_load(c,rsp,8); c->gpr[4]=rsp+8;
}
static inline uint64_t lx_sx(uint64_t v, uint32_t w) {
  uint64_t m=lx_mask(w), s=1ull<<(w-1); v&=m; return (v^s)-s;
}
static inline uint64_t lx_rol(uint64_t v,uint32_t n,uint32_t w) {
  uint64_t m=lx_mask(w); n%=w; return n?((v<<n)|(v>>(w-n)))&m:v&m;
}
static inline uint64_t lx_ror(uint64_t v,uint32_t n,uint32_t w) {
  uint64_t m=lx_mask(w); n%=w; return n?((v>>n)|(v<<(w-n)))&m:v&m;
}
/* Rotates through the carry: the carry is the bit above the value, in and out. */
static inline uint64_t lx_rcl(uint64_t v,uint32_t n,uint32_t w,uint64_t *c) {
  uint32_t z=w+1;n%=z;__uint128_t m=(((__uint128_t)1<<z)-1),q=(v&lx_mask(w))|((__uint128_t)*c<<w);
  q=n?((q<<n)|(q>>(z-n)))&m:q;*c=(uint64_t)(q>>w)&1;return (uint64_t)q&lx_mask(w);
}
static inline uint64_t lx_rcr(uint64_t v,uint32_t n,uint32_t w,uint64_t *c) {
  uint32_t z=w+1;return lx_rcl(v,z-n%z,w,c);
}
static inline void lx_unsupported(Cpu *c,uint64_t a,uint32_t cls) {
  c->rip=a; c->unsupported_address=a; c->unsupported_class=cls; c->halted=1;
}
void lx_host_import(Cpu *c,uint32_t index);
void lx_trace_instruction(Cpu *c,uint64_t rip,uint64_t flags,uint64_t r0,uint64_t r1,
  uint64_t r2,uint64_t r3,uint64_t r4,uint64_t r5,uint64_t r6,uint64_t r7);
void lx_dispatch(Cpu *c);
/* After a guest call that did not come back to `back` with rsp just above `slot`, where its return
   address was (c_unwind.rs). 0: it came back after all. 1: the calling function must return. */
__attribute__((cold)) int lx_return(Cpu *c,uint64_t slot,uint64_t back,uint64_t site);
"#;
