pub const SIMD_HEADER: &str = r#"
#if defined(__wasm_simd128__)
#include <wasm_simd128.h>
#endif
enum { LX_VADD, LX_VSUB, LX_VMUL, LX_VDIV, LX_VMIN, LX_VMAX, LX_VSQRT };
enum { LX_VAND, LX_VANDN, LX_VOR, LX_VXOR };

static inline void lx_vec_get(Cpu *c,int r,uint64_t a,uint32_t n,uint8_t *v) {
  if (r>=16) memcpy(v,&c->x87.registers[r-16].significand,n);
  else if (r>=0) memcpy(v,c->ymm[r].bytes,n);
  else if (lx_range(c,a,n)) lx_guest_read(LX_RESOLVED(c),v,n);
  else memset(v,0,n);
}
static inline void lx_vec_put(Cpu *c,int r,uint64_t a,uint32_t n,const uint8_t *v) {
  if (r>=16) { memcpy(&c->x87.registers[r-16].significand,v,n);c->x87.mmx_active=1;c->x87.tag=0; }
  else if (r>=0) memcpy(c->ymm[r].bytes,v,n);
  else if (lx_range_write(c,a,n)) lx_guest_write(LX_RESOLVED(c),v,n);
}
static inline void lx_vec_zero_upper(Cpu *c,int r) {
  if (r>=0&&r<16) memset(c->ymm[r].bytes+16,0,16);
}
/* A scalar move into an XMM register zeroes the register's bytes from n up to 16. */
static inline void lx_vec_clear_from(Cpu *c,int r,uint32_t n) {
  if (r>=0&&r<16&&n<16) memset(c->ymm[r].bytes+n,0,16-n);
}
static inline void lx_vec_move(Cpu *c,int dr,uint64_t da,int sr,uint64_t sa,
                               uint32_t n,int zero_upper) {
  uint8_t v[32]; lx_vec_get(c,sr,sa,n,v); lx_vec_put(c,dr,da,n,v);
  if (zero_upper) lx_vec_zero_upper(c,dr);
}
static inline uint64_t lx_vec_u64(Cpu*c,int r){uint64_t v=0;lx_vec_get(c,r,0,8,(uint8_t*)&v);return v;}
static inline void lx_vec_from_u64(Cpu*c,int r,uint64_t v,uint32_t n,int zu){
  uint8_t q[8]={0};memcpy(q,&v,n);lx_vec_put(c,r,0,n,q);if(zu)lx_vec_zero_upper(c,r);}
static inline void lx_vec_approx(Cpu*c,int rsqrt,int d,int mr,int ar,uint64_t aa,uint32_t n,int scalar,int zu){
  uint8_t a[32],z[32];lx_vec_get(c,ar,aa,scalar?4:n,a);lx_vec_get(c,mr,0,n,z);for(uint32_t i=0;i<(scalar?1:n/4);i++){
    float x,r;memcpy(&x,a+i*4,4);r=rsqrt?1.0f/sqrtf(x):1.0f/x;uint32_t q;memcpy(&q,&r,4);
    q=(q+0x400u)&0xfffff800u;memcpy(&r,&q,4);memcpy(z+i*4,&r,4);}lx_vec_put(c,d,0,n,z);
  if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_fp_compare_flags(Cpu*c,int ar,uint64_t aa,int br,uint64_t ba,uint32_t ew,int quiet){
#if defined(LX_NATIVE_X86) /* the instruction itself, which also sets MXCSR's flags */
  uint8_t l[16]={0},r[16]={0};__m128 v,w;uint8_t zf,pf,cf;lx_vec_get(c,ar,aa,ew,l);lx_vec_get(c,br,ba,ew,r);
  memcpy(&v,l,16);memcpy(&w,r,16);
/* The block stores its flags. As flag outputs, clang changed CF before it read it. */
#define LX_COMIS(OP) __asm__ volatile(OP " %4,%3\n\tsetz %0\n\tsetp %1\n\tsetc %2" \
    :"=&q"(zf),"=&q"(pf),"=&q"(cf):"x"(v),"x"(w):"cc")
  if(ew==4&&quiet)LX_COMIS("ucomiss");else if(ew==4)LX_COMIS("comiss");
  else if(quiet)LX_COMIS("ucomisd");else LX_COMIS("comisd");
#undef LX_COMIS
  c->rflags=(c->rflags&~0x8d5ull)|(zf?0x40:0)|(pf?4:0)|(cf?1:0);return;
#endif
  uint8_t a[8],b[8];double x,y;lx_vec_get(c,ar,aa,ew,a);lx_vec_get(c,br,ba,ew,b);
  if(ew==4){float p,q;memcpy(&p,a,4);memcpy(&q,b,4);x=p;y=q;}else{memcpy(&x,a,8);memcpy(&y,b,8);}
  int u=isnan(x)||isnan(y),sn=0;if(ew==4){uint32_t p,q;memcpy(&p,a,4);memcpy(&q,b,4);
    sn=((p&0x7f800000u)==0x7f800000u&&(p&0x3fffffu))||((q&0x7f800000u)==0x7f800000u&&(q&0x3fffffu));}
  else{uint64_t p,q;memcpy(&p,a,8);memcpy(&q,b,8);sn=((p&0x7ff0000000000000ull)==0x7ff0000000000000ull&&(p&0x7ffffffffffffull))||
    ((q&0x7ff0000000000000ull)==0x7ff0000000000000ull&&(q&0x7ffffffffffffull));}
  c->rflags=(c->rflags&~0x8d5ull)|(u?0x45:(x<y?1:(x==y?0x40:0)));if(sn||(u&&!quiet))c->mxcsr|=1;}
static inline void lx_vec_logic(Cpu *c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                uint32_t n,int zero_upper) {
  uint8_t x[32],y[32],z[32]; lx_vec_get(c,ar,aa,n,x); lx_vec_get(c,br,ba,n,y);
#if defined(__wasm_simd128__)
  if(n>=16){for(uint32_t base=0;base<n;base+=16){v128_t a=wasm_v128_load(x+base),b=wasm_v128_load(y+base),q;
    if(op==LX_VAND)q=wasm_v128_and(a,b);else if(op==LX_VANDN)q=wasm_v128_and(wasm_v128_not(a),b);
    else if(op==LX_VOR)q=wasm_v128_or(a,b);else q=wasm_v128_xor(a,b);wasm_v128_store(z+base,q);}}
  else
#endif
  for (uint32_t i=0;i<n;i++) {
    if (op==LX_VAND) z[i]=x[i]&y[i]; else if (op==LX_VANDN) z[i]=(~x[i])&y[i];
    else if (op==LX_VOR) z[i]=x[i]|y[i]; else z[i]=x[i]^y[i];
  }
  lx_vec_put(c,d,0,n,z); if (zero_upper) lx_vec_zero_upper(c,d);
}
static inline void lx_vec_int(Cpu *c,int sub,int d,int ar,uint64_t aa,int br,uint64_t ba,
                              uint32_t n,uint32_t ew,int zero_upper) {
  uint8_t a[32],b[32],z[32]; lx_vec_get(c,ar,aa,n,a); lx_vec_get(c,br,ba,n,b);
  for(uint32_t i=0;i<n;i+=ew) { uint64_t x=0,y=0,r; memcpy(&x,a+i,ew); memcpy(&y,b+i,ew);
    r=sub?x-y:x+y; memcpy(z+i,&r,ew); }
  lx_vec_put(c,d,0,n,z); if(zero_upper) lx_vec_zero_upper(c,d);
}
static inline uint64_t lx_low_qword(Cpu *c,int r) {
  uint64_t v=0;lx_vec_get(c,r,0,8,(uint8_t*)&v);return v;
}
static inline void lx_extrq(Cpu *c,int d,uint32_t length,uint32_t index) {
  uint64_t v=lx_low_qword(c,d); length&=63; index&=63; if(!length)length=64;
  uint64_t mask=length==64?UINT64_MAX:((1ull<<length)-1); v=(v>>index)&mask;
  memset(c->ymm[d].bytes,0,16); memcpy(c->ymm[d].bytes,&v,8);
}
static inline void lx_insertq(Cpu *c,int d,int s,uint32_t length,uint32_t index) {
  uint64_t a=lx_low_qword(c,d),b=lx_low_qword(c,s); length&=63; index&=63;
  if(!length)length=64; uint64_t bits=length==64?UINT64_MAX:((1ull<<length)-1);
  uint64_t mask=bits<<index; a=(a&~mask)|((b<<index)&mask); memcpy(c->ymm[d].bytes,&a,8);
}
static inline uint32_t lx_f32_bits(float v) { uint32_t q; memcpy(&q,&v,4); return q; }
static inline float lx_bits_f32(uint32_t v) { float q; memcpy(&q,&v,4); return q; }
static inline uint64_t lx_f64_bits(double v) { uint64_t q; memcpy(&q,&v,8); return q; }
static inline double lx_bits_f64(uint64_t v) { double q; memcpy(&q,&v,8); return q; }
static inline float lx_daz32(Cpu *c,float v) {
  uint32_t q=lx_f32_bits(v);if(!(q&0x7f800000u)&&(q&0x7fffffu)){
    if(c->mxcsr&64)return lx_bits_f32(q&0x80000000u);c->mxcsr|=2;}return v;
}
static inline double lx_daz64(Cpu *c,double v) {
  uint64_t q=lx_f64_bits(v);if(!(q&0x7ff0000000000000ull)&&(q&0xfffffffffffffull)){
    if(c->mxcsr&64)return lx_bits_f64(q&0x8000000000000000ull);c->mxcsr|=2;}return v;
}
/* The same for the operations that do not report a denormal. */
static inline uint32_t lx_daz_bits32(Cpu *c,uint32_t q) {
  return (c->mxcsr&64)&&!(q&0x7f800000u)?q&0x80000000u:q;
}
static inline uint64_t lx_daz_bits64(Cpu *c,uint64_t q) {
  return (c->mxcsr&64)&&!(q&0x7ff0000000000000ull)?q&0x8000000000000000ull:q;
}
static inline float lx_ftz32(Cpu *c,float v) {
  uint32_t q=lx_f32_bits(v); if ((c->mxcsr&0x8000) && !(q&0x7f800000u) && (q&0x7fffffu))
    return lx_bits_f32(q&0x80000000u); return v;
}
static inline double lx_ftz64(Cpu *c,double v) {
  uint64_t q=lx_f64_bits(v); if ((c->mxcsr&0x8000) && !(q&0x7ff0000000000000ull) &&
      (q&0xfffffffffffffull)) return lx_bits_f64(q&0x8000000000000000ull); return v;
}
static inline float lx_nan32(float v) {
  uint32_t q=lx_f32_bits(v); return isnan(v)?lx_bits_f32((q&0x80000000u)|0x7fc00000u):v;
}
static inline double lx_nan64(double v) {
  uint64_t q=lx_f64_bits(v); return isnan(v)?
    lx_bits_f64((q&0x8000000000000000ull)|0x7ff8000000000000ull):v;
}
static inline int lx_round_mode(uint32_t mxcsr) {
  switch((mxcsr>>13)&3) { case 1:return FE_DOWNWARD; case 2:return FE_UPWARD;
    case 3:return FE_TOWARDZERO; default:return FE_TONEAREST; }
}
/* fegetround and fetestexcept(FE_ALL_EXCEPT); on arm64 FPCR's RMode and FPSR's cumulative bits
   read in place (the FE_ values are those bits), not a libm call: a read does not stall. */
#if defined(__aarch64__)
_Static_assert(FE_UPWARD==0x400000&&FE_TOWARDZERO==0xc00000&&FE_INVALID==1&&FE_INEXACT==16,
  "arm64's FE_ values are FPCR's and FPSR's bits");
static inline int lx_fe_round(void){uint64_t v;__asm__ volatile("mrs %0, fpcr":"=r"(v)::"memory");
  return (int)(v&0xc00000);}
static inline int lx_fe_flags(void){uint64_t v;__asm__ volatile("mrs %0, fpsr":"=r"(v)::"memory");
  return (int)(v&FE_ALL_EXCEPT);}
#elif !defined(__wasm__)
static inline int lx_fe_round(void){return fegetround();}
static inline int lx_fe_flags(void){return fetestexcept(FE_ALL_EXCEPT);}
#endif
/* MXCSR's exception flags as the host's FE_ bits (the denormal flag has none). */
static inline int lx_fp_flags(uint32_t mxcsr) {
  return (mxcsr&1?FE_INVALID:0)|(mxcsr&4?FE_DIVBYZERO:0)|(mxcsr&8?FE_OVERFLOW:0)|
    (mxcsr&16?FE_UNDERFLOW:0)|(mxcsr&32?FE_INEXACT:0);
}
static inline void lx_fp_status(Cpu *c,int raised) {
  if(raised&FE_INVALID)c->mxcsr|=1; if(raised&FE_DIVBYZERO)c->mxcsr|=4;
  if(raised&FE_OVERFLOW)c->mxcsr|=8; if(raised&FE_UNDERFLOW)c->mxcsr|=16;
  if(raised&FE_INEXACT)c->mxcsr|=32;
}
static inline float lx_fp32(Cpu *c,int op,float a,float b) {
  a=lx_daz32(c,a); b=lx_daz32(c,b); float r;
  if (op==LX_VADD) r=a+b; else if(op==LX_VSUB) r=a-b; else if(op==LX_VMUL) r=a*b;
  else if(op==LX_VDIV) r=a/b; else if(op==LX_VSQRT) r=sqrtf(b);
  else if(op==LX_VMIN) r=(isnan(a)||isnan(b)||a==b)?b:(a<b?a:b);
  else r=(isnan(a)||isnan(b)||a==b)?b:(a>b?a:b); return lx_ftz32(c,lx_nan32(r));
}
static inline double lx_fp64(Cpu *c,int op,double a,double b) {
  a=lx_daz64(c,a); b=lx_daz64(c,b); double r;
  if (op==LX_VADD) r=a+b; else if(op==LX_VSUB) r=a-b; else if(op==LX_VMUL) r=a*b;
  else if(op==LX_VDIV) r=a/b; else if(op==LX_VSQRT) r=sqrt(b);
  else if(op==LX_VMIN) r=(isnan(a)||isnan(b)||a==b)?b:(a<b?a:b);
  else r=(isnan(a)||isnan(b)||a==b)?b:(a>b?a:b); return lx_ftz64(c,lx_nan64(r));
}
static inline void lx_vec_fp(Cpu *c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,
                             uint32_t n,uint32_t ew,uint32_t scalar,int zero_upper) {
  uint8_t a[32],b[32],z[32]; lx_vec_get(c,ar,aa,n,a); lx_vec_get(c,br,ba,n,b); memcpy(z,a,n);
  uint32_t lanes=scalar?1:n/ew;
#if !defined(__wasm__)
  /* The fold first: the hardware's flags may be the guest's not yet folded. Writing the
     rounding mode or the flags is the slow part on arm64 (msr fpcr/fpsr), so each is written
     only when it must be: the mode when the guest's differs from the host's, and the flags
     when the hardware holds one MXCSR lacks. A flag MXCSR already has may stay raised: it is
     sticky there, so the test after still adds exactly this operation's. */
  lx_mxcsr_fold(c); int old_round=lx_fe_round(),round=lx_round_mode(c->mxcsr);
  if(round!=old_round)fesetround(round);
  int held=lx_fe_flags(); if(held&~lx_fp_flags(c->mxcsr))feclearexcept(held);
#endif
  for(uint32_t i=0;i<lanes;i++) { if(ew==4) { float x,y,r; memcpy(&x,a+i*4,4);
    memcpy(&y,b+i*4,4); r=lx_fp32(c,op,x,y); memcpy(z+i*4,&r,4); }
    else { double x,y,r; memcpy(&x,a+i*8,8); memcpy(&y,b+i*8,8);
      r=lx_fp64(c,op,x,y); memcpy(z+i*8,&r,8); } }
#if !defined(__wasm__)
  lx_fp_status(c,lx_fe_flags()); if(round!=old_round)fesetround(old_round);
#endif
  lx_vec_put(c,d,0,n,z); if(zero_upper) lx_vec_zero_upper(c,d);
}
"#;
