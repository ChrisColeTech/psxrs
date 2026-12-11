//! A vector operand's bytes in and out: an XMM/YMM or MMX register, or guest memory. Emitted
//! before `c_simd.rs`, whose helpers use them.

pub const VEC_ACCESS_HEADER: &str = r#"
/* Inlined into each helper, where the width is a constant: a fixed-size copy, not a call to
   a variable-length `memcpy` (a fifth of First Light's busiest thread's helper time). */
#define LX_VEC_INLINE __attribute__((always_inline))
static inline LX_VEC_INLINE void lx_vec_get(Cpu *c,int r,uint64_t a,uint32_t n,uint8_t *v) {
  if (r>=16) memcpy(v,&c->x87.registers[r-16].significand,n);
  else if (r>=0) memcpy(v,c->ymm[r].bytes,n);
  /* In range is its own offset, with no thread-local written (`c_watch.rs`). */
  else if (!LX_OUTSIDE(c,a,n)) lx_guest_read(LX_MEMORY_BASE(c)+a,v,n);
  else if (lx_range(c,a,n)) lx_guest_read(LX_RESOLVED(c),v,n);
  else memset(v,0,n);
}
static inline LX_VEC_INLINE void lx_vec_put(Cpu *c,int r,uint64_t a,uint32_t n,const uint8_t *v) {
  if (r>=16) { memcpy(&c->x87.registers[r-16].significand,v,n);c->x87.mmx_active=1;c->x87.tag=0; }
  else if (r>=0) memcpy(c->ymm[r].bytes,v,n);
  else if (!LX_OUTSIDE(c,a,n)) lx_guest_write(LX_MEMORY_BASE(c)+a,v,n);
  else if (lx_range_write(c,a,n)) lx_guest_write(LX_RESOLVED(c),v,n);
}
"#;
