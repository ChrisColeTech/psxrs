//! The guest accessors: the range check, the gfx-tagged address resolution, byte loads/stores and
//! the two atomic compare-exchanges. They are emitted after `Cpu` and before every helper that
//! reads guest memory (`c_watch`, `c_simd`, the x87 families).

pub const ACCESS_HEADER: &str = r#"
/* A guest address with the console's gfx tag (bits 40-41 = 2) names the same pages as the low
   40-bit address. It is a CPU address only when the host's resolver (`Cpu.gfx_resolve`, the
   run's committed-range check) says the low range is committed and CPU-mapped; a tagged address
   whose low range is GPU-only or uncommitted stops by name, never by dereferencing the tag. */
#define LX_GFX_TAG (2ull<<40)
#define LX_GFX_TAG_BITS (3ull<<40)
#define LX_GFX_LOW(a) ((a)&0xffffffffffull)
static _Thread_local uint64_t lx_access_offset;
static _Thread_local int lx_access_write;
#define LX_RESOLVED(c) (LX_MEMORY_BASE(c)+lx_access_offset)
static inline int lx_range(Cpu *c, uint64_t a, uint32_t n) {
  lx_access_offset=a;
  if (!LX_OUTSIDE(c,a,n)) return 1;
  if (c->gfx_resolve && (a&LX_GFX_TAG_BITS)==LX_GFX_TAG) {
    uint64_t low=LX_GFX_LOW(a);
    if (c->gfx_resolve(low,n,lx_access_write) && !LX_OUTSIDE(c,low,n)) {
      lx_access_offset=low; return 1;
    }
  }
  c->unsupported_address=a;
  c->unsupported_class=(a&LX_GFX_TAG_BITS)==LX_GFX_TAG?13:5;
  c->halted=1; return 0;
}
/* A write helper: the resolver is asked for the CPU write bit. */
static inline int lx_range_write(Cpu *c, uint64_t a, uint32_t n) {
  int old=lx_access_write; lx_access_write=1;
  int ok=lx_range(c,a,n); lx_access_write=old; return ok;
}
static inline uint64_t lx_load(Cpu *c, uint64_t a, uint32_t n) {
  lx_access_write=0;
  return lx_range(c,a,n) ? lx_guest_get(LX_RESOLVED(c),n) : 0;
}
/* Stores `value` if memory still holds `*seen`, in one atomic step; if not, reads what it holds
   into `*seen` and returns 0. A bad address has stopped the run, so the caller's loop must end. */
static inline int lx_cas(Cpu *c,uint64_t a,uint32_t n,uint64_t *seen,uint64_t value) {
  lx_access_write=1;
  if (!lx_range(c,a,n)) return 1;
  void *p=(void*)(uintptr_t)LX_RESOLVED(c); uint8_t same;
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
  lx_access_write=1;
  if (!lx_range(c,a,16)) return 0;
#if defined(LX_NATIVE_X86)
  uint8_t same; __asm__ volatile("lock cmpxchg16b %1\n\tsete %0"
    :"=q"(same),"+m"(*(unsigned __int128*)(uintptr_t)LX_RESOLVED(c)),"+a"(*low),"+d"(*high)
    :"b"(new_low),"c"(new_high):"cc","memory");
  return same;
#else
  if (((uintptr_t)(LX_RESOLVED(c)))&15) {
    c->unsupported_address=a; c->unsupported_class=11; c->halted=1; return 0;
  }
  unsigned __int128 expected=((unsigned __int128)*high<<64)|*low;
  unsigned __int128 wanted=((unsigned __int128)new_high<<64)|new_low;
  int same=__atomic_compare_exchange_n((unsigned __int128*)(uintptr_t)LX_RESOLVED(c),
    &expected,wanted,0,__ATOMIC_SEQ_CST,__ATOMIC_SEQ_CST);
  if(!same){*low=(uint64_t)expected;*high=(uint64_t)(expected>>64);}
  return same;
#endif
}
/* A host import returns like a guest function: pop the return address its caller pushed. */
static inline void lx_import_return(Cpu *c) {
  uint64_t rsp=c->gpr[4]; c->rip=lx_load(c,rsp,8); c->gpr[4]=rsp+8;
}
"#;
