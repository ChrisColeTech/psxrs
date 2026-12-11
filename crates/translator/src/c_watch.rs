//! The guest store, and the opt-in watch that names a writer (`c_header.rs`, emitted after it).
//!
//! **Diagnostic, opt-in.** With `PSXRS_DIAG_WATCH=<hex>` every guest store that covers the
//! watched address prints its value, size, and the last guest call site (`rip`), naming a
//! pointer's writer (`docs/waves/M7.md` §20). Nothing prints without the variable.

pub const WATCH_HEADER: &str = r#"
static uint64_t lx_watch_address; static int lx_watch_ready;
static inline int lx_watched(uint64_t a, uint32_t n) {
  if(!lx_watch_ready) {
    const char *v=getenv("PSXRS_DIAG_WATCH");
    lx_watch_address=v?strtoull(v,0,16):~0ull; lx_watch_ready=1; }
  return lx_watch_address!=~0ull && a<lx_watch_address+8 && lx_watch_address<a+n;
}
/* A class-5 access names its generated C line (`PSXRS_DIAG_FAULT`); the halt's rip is the last
   transfer, not the access. A raw read serves the halt report, whose stack is data, not a
   pointer to follow. */
static inline int lx_range_at(Cpu *c,uint64_t a,uint32_t n,const char *f,int l) {
  if (lx_range(c,a,n)) return 1;
  static int on=-1; if (on<0) on=getenv("PSXRS_DIAG_FAULT")!=0;
  if (on) { fprintf(stderr,"lift range fault at=%llx n=%u %s:%d\n",
    (unsigned long long)a,n,f,l); fflush(stderr); }
  return 0;
}
static inline uint64_t lx_load_raw(Cpu *c,uint64_t a,uint32_t n) {
  return lx_range(c,a,n) ? lx_guest_get(LX_MEMORY_BASE(c)+a,n) : 0;
}
/* An address inside the guest's range is its own offset: no resolver, so neither thread-local
   is written (each is a `_tlv_get_addr` call in a dylib on macOS, about a tenth of First
   Light's busiest guest thread). Every other address goes through `lx_range_at` as before.
   The in-range access is inlined at each call site; the rest stays one call (`*_outside`). */
#define LX_ACCESS_INLINE __attribute__((always_inline))
#define LX_ACCESS_OUTLINE __attribute__((noinline))
static inline LX_ACCESS_OUTLINE uint64_t lx_load_outside(Cpu *c,uint64_t a,uint32_t n,
    const char *f,int l) {
  lx_access_write=0;
  return lx_range_at(c,a,n,f,l) ? lx_guest_get(LX_RESOLVED(c),n) : 0;
}
static inline LX_ACCESS_INLINE uint64_t lx_load_at(Cpu *c,uint64_t a,uint32_t n,
    const char *f,int l) {
  if (!LX_OUTSIDE(c,a,n)) return lx_guest_get(LX_MEMORY_BASE(c)+a,n);
  return lx_load_outside(c,a,n,f,l);
}
#define lx_load(c,a,n) lx_load_at((c),(a),(n),__FILE__,__LINE__)
static inline LX_ACCESS_OUTLINE void lx_store_outside(Cpu *c,uint64_t a,uint32_t n,uint64_t v,
    const char *file,int line) {
  lx_access_write=1;
  if (lx_range_at(c,a,n,file,line)) {
    if (lx_watched(a,n)) {
      fprintf(stderr,"lift watch store at=%llx n=%u value=%llx rip=%llx rsp=%llx\n",
        (unsigned long long)a,n,(unsigned long long)v,(unsigned long long)c->rip,
        (unsigned long long)c->gpr[4]);
      fflush(stderr);
    }
    lx_guest_put(LX_RESOLVED(c),n,v);
  }
}
static inline LX_ACCESS_INLINE void lx_store_at(Cpu *c,uint64_t a,uint32_t n,
    uint64_t v,const char *file,int line) {
  if (!LX_OUTSIDE(c,a,n) && !lx_watched(a,n)) { lx_guest_put(LX_MEMORY_BASE(c)+a,n,v); return; }
  lx_store_outside(c,a,n,v,file,line);
}
#define lx_store(c,a,n,v) lx_store_at((c),(a),(n),(v),__FILE__,__LINE__)
"#;
