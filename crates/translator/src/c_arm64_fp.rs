//! Packed normal-input arithmetic; exceptional inputs retain the scalar portable semantics.
pub const ARM64_FP_HEADER: &str = r#"
#if defined(__aarch64__)
#include <arm_neon.h>
#pragma STDC FENV_ACCESS ON
static inline LX_ALWAYS_INLINE int lx_normal_ps(
    Cpu*c,int op,const uint8_t*a,const uint8_t*b,uint8_t*z,uint32_t n) {
  if(op>LX_VDIV)return 0;
  uint32x4_t exponent=vdupq_n_u32(0x7f800000u),zero=vdupq_n_u32(0);
  /* Check every lane before arithmetic: falling back must not leave extra FP exceptions. */
  for(uint32_t i=0;i<n;i+=16) {
    uint32x4_t x,y;memcpy(&x,a+i,16);memcpy(&y,b+i,16);
    x=vandq_u32(x,exponent);y=vandq_u32(y,exponent);
    uint32x4_t bad=vorrq_u32(vceqq_u32(x,zero),vceqq_u32(x,exponent));
    bad=vorrq_u32(bad,vorrq_u32(vceqq_u32(y,zero),vceqq_u32(y,exponent)));
    if(vmaxvq_u32(bad))return 0;
  }
  for(uint32_t i=0;i<n;i+=16) {
    float32x4_t x,y,r;memcpy(&x,a+i,16);memcpy(&y,b+i,16);
    if(op==LX_VADD)r=vaddq_f32(x,y);else if(op==LX_VSUB)r=vsubq_f32(x,y);
    else if(op==LX_VMUL)r=vmulq_f32(x,y);else r=vdivq_f32(x,y);
    /* Normal finite inputs cannot produce a NaN for these four operations. Preserve
       the portable lane's signed output flush, including exact subnormal results. */
    uint32x4_t bits=vreinterpretq_u32_f32(r);
    if(c->mxcsr&0x8000) {
      uint32x4_t tiny=vceqq_u32(vandq_u32(bits,exponent),zero);
      uint32x4_t sign=vandq_u32(bits,vdupq_n_u32(0x80000000u));
      bits=vbslq_u32(tiny,sign,bits);
    }
    memcpy(z+i,&bits,16);
  }
  return 1;
}
#pragma STDC FENV_ACCESS OFF
#endif
"#;
