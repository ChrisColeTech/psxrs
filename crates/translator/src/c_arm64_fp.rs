//! Packed normal-input arithmetic; exceptional inputs retain the scalar portable semantics.
pub const ARM64_FP_HEADER: &str = r#"
#if defined(__aarch64__)
#include <arm_neon.h>
#pragma STDC FENV_ACCESS ON
static inline LX_ALWAYS_INLINE int lx_normal_ps(
    Cpu*c,int op,const uint8_t*a,const uint8_t*b,uint8_t*z,uint32_t n) {
  if(op>LX_VDIV)return 0;
  uint32x4_t exponent=vdupq_n_u32(0x7f800000u),zero=vdupq_n_u32(0);
  uint32x4_t magnitude=vdupq_n_u32(0x7fffffffu),smallest=vdupq_n_u32(0x00800000u);
  /* Check every lane before arithmetic: falling back must not leave extra FP exceptions.
     A true zero is taken (x86 and arm64 agree on its results and flags), except as a
     divisor; a denormal, infinity or NaN is not. */
  for(uint32_t i=0;i<n;i+=16) {
    uint32x4_t x,y;memcpy(&x,a+i,16);memcpy(&y,b+i,16);
    x=vandq_u32(x,magnitude);y=vandq_u32(y,magnitude);
    uint32x4_t bad=vorrq_u32(vcgeq_u32(x,exponent),vcgeq_u32(y,exponent));
    bad=vorrq_u32(bad,vandq_u32(vmvnq_u32(vceqq_u32(x,zero)),vcltq_u32(x,smallest)));
    uint32x4_t tiny=vcltq_u32(y,smallest);
    if(op!=LX_VDIV)tiny=vandq_u32(tiny,vmvnq_u32(vceqq_u32(y,zero)));
    bad=vorrq_u32(bad,tiny);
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
/* A scalar float32 lane in the guest's nearest mode, the host's own: normal finite inputs,
   add/subtract/multiply/divide. The upper lanes are `a`'s, already in `z`. The flags land in
   FPSR as the packed lanes' do. Out-of-line `lx_fp32` and `lx_round_mode` (strict-FP, never
   inlined into a lane) were half of First Light's busiest guest thread at the pier. */
static inline LX_ALWAYS_INLINE int lx_normal_ss(
    Cpu*c,int op,const uint8_t*a,const uint8_t*b,uint8_t*z) {
  if(op>LX_VDIV||(c->mxcsr&0x6000))return 0;
  uint32_t x,y;memcpy(&x,a,4);memcpy(&y,b,4);
  /* As `lx_normal_ps`: a true zero is taken, except as a divisor. */
  uint32_t mx=x&0x7fffffffu,my=y&0x7fffffffu;
  if(mx>=0x7f800000u||my>=0x7f800000u)return 0;
  if((mx&&mx<0x00800000u)||(my<0x00800000u&&(my||op==LX_VDIV)))return 0;
  float fx,fy,r;memcpy(&fx,&x,4);memcpy(&fy,&y,4);
  if(op==LX_VADD)r=fx+fy;else if(op==LX_VSUB)r=fx-fy;
  else if(op==LX_VMUL)r=fx*fy;else r=fx/fy;
  uint32_t bits;memcpy(&bits,&r,4);
  if((c->mxcsr&0x8000)&&!(bits&0x7f800000u))bits&=0x80000000u;
  memcpy(z,&bits,4);
  return 1;
}
/* `lx_normal_ss` at the call site, on the registers themselves: no 16-byte copies in and out,
   no call. The operands are constants there, so only one form's code is left. A memory operand
   is read where it lies when it is inside the guest's range; anything else takes the helper. */
static inline LX_ALWAYS_INLINE int lx_ss_fast(
    Cpu*c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu) {
  (void)aa;
  if(ar<0||ar>=16||br>=16)return 0;
  uint8_t b[4];
  if(br>=0)memcpy(b,c->ymm[br].bytes,4);
  else if(!LX_OUTSIDE(c,ba,4))memcpy(b,(const void*)(uintptr_t)(LX_MEMORY_BASE(c)+ba),4);
  else return 0;
  uint8_t z[4];
  if(!lx_normal_ss(c,op,c->ymm[ar].bytes,b,z))return 0;
  if(d!=ar)memcpy(c->ymm[d].bytes+4,c->ymm[ar].bytes+4,12);
  memcpy(c->ymm[d].bytes,z,4);
  if(zu)memset(c->ymm[d].bytes+16,0,16);
  return 1;
}
/* `lx_normal_ps` at the call site, as `lx_ss_fast`: four lanes in the guest's nearest mode.
   The out-of-line forms (`lx_add_ps128`, ...) were a seventh of the same thread. */
static inline LX_ALWAYS_INLINE int lx_ps_fast(
    Cpu*c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu) {
  (void)aa;
  if(ar<0||ar>=16||br>=16||(c->mxcsr&0x6000))return 0;
  uint8_t b[16],z[16];
  if(br>=0)memcpy(b,c->ymm[br].bytes,16);
  else if(!LX_OUTSIDE(c,ba,16))memcpy(b,(const void*)(uintptr_t)(LX_MEMORY_BASE(c)+ba),16);
  else return 0;
  if(!lx_normal_ps(c,op,c->ymm[ar].bytes,b,z,16))return 0;
  memcpy(c->ymm[d].bytes,z,16);
  if(zu)memset(c->ymm[d].bytes+16,0,16);
  return 1;
}
#pragma STDC FENV_ACCESS OFF
#else
#define lx_ss_fast(c,op,d,ar,aa,br,ba,zu) 0
#define lx_ps_fast(c,op,d,ar,aa,br,ba,zu) 0
#endif
/* A packed float32 add, subtract, multiply or divide of 16 bytes, likewise. */
#define LX_PS(TAG,OP,c,d,ar,aa,br,ba,zu) \
  do{if(!lx_ps_fast(c,OP,d,ar,aa,br,ba,zu))lx_##TAG##_ps128(c,d,ar,aa,br,ba,zu);}while(0)
/* A scalar float32 add, subtract, multiply or divide as the generated code calls it. */
#define LX_SS(TAG,OP,c,d,ar,aa,br,ba,zu) \
  do{if(!lx_ss_fast(c,OP,d,ar,aa,br,ba,zu))lx_##TAG##_ss(c,d,ar,aa,br,ba,zu);}while(0)
"#;
