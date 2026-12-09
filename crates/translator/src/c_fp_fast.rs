pub const FP_FAST_HEADER: &str = r#"
#if defined(__wasm_simd128__)
typedef v128_t lx_ps; typedef v128_t lx_pd;
#define LX_PS_ADD(a,b) wasm_f32x4_add(a,b)
#define LX_PS_SUB(a,b) wasm_f32x4_sub(a,b)
#define LX_PS_MUL(a,b) wasm_f32x4_mul(a,b)
#define LX_PS_DIV(a,b) wasm_f32x4_div(a,b)
#define LX_PS_MIN(a,b) wasm_f32x4_pmin(a,b)
#define LX_PS_MAX(a,b) wasm_f32x4_pmax(a,b)
#define LX_PS_SQRT(a) wasm_f32x4_sqrt(a)
#define LX_PD_ADD(a,b) wasm_f64x2_add(a,b)
#define LX_PD_SUB(a,b) wasm_f64x2_sub(a,b)
#define LX_PD_MUL(a,b) wasm_f64x2_mul(a,b)
#define LX_PD_DIV(a,b) wasm_f64x2_div(a,b)
#define LX_PD_MIN(a,b) wasm_f64x2_pmin(a,b)
#define LX_PD_MAX(a,b) wasm_f64x2_pmax(a,b)
#define LX_PD_SQRT(a) wasm_f64x2_sqrt(a)
#define LX_SS_add(a,b) wasm_f32x4_replace_lane(a,0,wasm_f32x4_extract_lane(LX_PS_ADD(a,b),0))
#define LX_SS_sub(a,b) wasm_f32x4_replace_lane(a,0,wasm_f32x4_extract_lane(LX_PS_SUB(a,b),0))
#define LX_SS_mul(a,b) wasm_f32x4_replace_lane(a,0,wasm_f32x4_extract_lane(LX_PS_MUL(a,b),0))
#define LX_SS_div(a,b) wasm_f32x4_replace_lane(a,0,wasm_f32x4_extract_lane(LX_PS_DIV(a,b),0))
#define LX_SS_min(a,b) wasm_f32x4_replace_lane(a,0,wasm_f32x4_extract_lane(LX_PS_MIN(a,b),0))
#define LX_SS_max(a,b) wasm_f32x4_replace_lane(a,0,wasm_f32x4_extract_lane(LX_PS_MAX(a,b),0))
#define LX_SD_add(a,b) wasm_f64x2_replace_lane(a,0,wasm_f64x2_extract_lane(LX_PD_ADD(a,b),0))
#define LX_SD_sub(a,b) wasm_f64x2_replace_lane(a,0,wasm_f64x2_extract_lane(LX_PD_SUB(a,b),0))
#define LX_SD_mul(a,b) wasm_f64x2_replace_lane(a,0,wasm_f64x2_extract_lane(LX_PD_MUL(a,b),0))
#define LX_SD_div(a,b) wasm_f64x2_replace_lane(a,0,wasm_f64x2_extract_lane(LX_PD_DIV(a,b),0))
#define LX_SD_min(a,b) wasm_f64x2_replace_lane(a,0,wasm_f64x2_extract_lane(LX_PD_MIN(a,b),0))
#define LX_SD_max(a,b) wasm_f64x2_replace_lane(a,0,wasm_f64x2_extract_lane(LX_PD_MAX(a,b),0))
#define LX_SSQRT(a,b) wasm_f32x4_replace_lane(a,0,wasm_f32x4_extract_lane(LX_PS_SQRT(b),0))
#define LX_DSQRT(a,b) wasm_f64x2_replace_lane(a,0,wasm_f64x2_extract_lane(LX_PD_SQRT(b),0))
#elif defined(LX_NATIVE_X86)
typedef __m128 lx_ps; typedef __m128d lx_pd;
/* Add and multiply are commutative to the compiler, which may swap their operands; x86 returns
   the first operand's NaN when both are NaN, so these are the instruction itself, in its order. */
#if defined(__AVX__)
#define LX_EXACT(NAME,OP,TYPE) static inline TYPE NAME(TYPE a,TYPE b){TYPE r; \
  __asm__("v" OP " %2,%1,%0":"=x"(r):"x"(a),"x"(b));return r;}
#else
#define LX_EXACT(NAME,OP,TYPE) static inline TYPE NAME(TYPE a,TYPE b){ \
  __asm__(OP " %1,%0":"+x"(a):"x"(b));return a;}
#endif
LX_EXACT(lx_addps,"addps",__m128) LX_EXACT(lx_mulps,"mulps",__m128)
LX_EXACT(lx_addpd,"addpd",__m128d) LX_EXACT(lx_mulpd,"mulpd",__m128d)
LX_EXACT(lx_addss,"addss",__m128) LX_EXACT(lx_mulss,"mulss",__m128)
LX_EXACT(lx_addsd,"addsd",__m128d) LX_EXACT(lx_mulsd,"mulsd",__m128d)
#define LX_PS_ADD(a,b) lx_addps(a,b)
#define LX_PS_SUB(a,b) _mm_sub_ps(a,b)
#define LX_PS_MUL(a,b) lx_mulps(a,b)
#define LX_PS_DIV(a,b) _mm_div_ps(a,b)
#define LX_PS_MIN(a,b) _mm_min_ps(a,b)
#define LX_PS_MAX(a,b) _mm_max_ps(a,b)
#define LX_PS_SQRT(a) _mm_sqrt_ps(a)
#define LX_PD_ADD(a,b) lx_addpd(a,b)
#define LX_PD_SUB(a,b) _mm_sub_pd(a,b)
#define LX_PD_MUL(a,b) lx_mulpd(a,b)
#define LX_PD_DIV(a,b) _mm_div_pd(a,b)
#define LX_PD_MIN(a,b) _mm_min_pd(a,b)
#define LX_PD_MAX(a,b) _mm_max_pd(a,b)
#define LX_PD_SQRT(a) _mm_sqrt_pd(a)
#define LX_SS_add(a,b) lx_addss(a,b)
#define LX_SS_sub(a,b) _mm_sub_ss(a,b)
#define LX_SS_mul(a,b) lx_mulss(a,b)
#define LX_SS_div(a,b) _mm_div_ss(a,b)
#define LX_SS_min(a,b) _mm_min_ss(a,b)
#define LX_SS_max(a,b) _mm_max_ss(a,b)
#define LX_SD_add(a,b) lx_addsd(a,b)
#define LX_SD_sub(a,b) _mm_sub_sd(a,b)
#define LX_SD_mul(a,b) lx_mulsd(a,b)
#define LX_SD_div(a,b) _mm_div_sd(a,b)
#define LX_SD_min(a,b) _mm_min_sd(a,b)
#define LX_SD_max(a,b) _mm_max_sd(a,b)
#define LX_SSQRT(a,b) _mm_move_ss(a,_mm_sqrt_ss(b))
#define LX_DSQRT(a,b) _mm_move_sd(a,_mm_sqrt_sd(b,b))
#endif

#if defined(__wasm_simd128__) || defined(LX_NATIVE_X86)
/* A scalar form reads only its own bytes of a memory operand. */
enum { LX_BYTES_ss=4,LX_BYTES_sd=8 };
#define LX_DEFINE_BIN(TAG,SUFFIX,TYPE,PACKED,SCALAR_PREFIX,SCALAR_NAME) \
static inline void lx_##TAG##_##SUFFIX##128(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){ \
  uint8_t a[16],b[16],z[16];TYPE x,y,q;lx_vec_get(c,ar,aa,16,a);lx_vec_get(c,br,ba,16,b); \
  memcpy(&x,a,16);memcpy(&y,b,16);q=PACKED(x,y);memcpy(z,&q,16);lx_vec_put(c,d,0,16,z);if(zu)lx_vec_zero_upper(c,d);} \
static inline void lx_##TAG##_##SUFFIX##256(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){ \
  uint8_t a[32],b[32],z[32];lx_vec_get(c,ar,aa,32,a);lx_vec_get(c,br,ba,32,b);for(int h=0;h<2;h++){ \
  TYPE x,y,q;memcpy(&x,a+h*16,16);memcpy(&y,b+h*16,16);q=PACKED(x,y);memcpy(z+h*16,&q,16);}lx_vec_put(c,d,0,32,z);(void)zu;} \
static inline void lx_##TAG##_##SCALAR_NAME(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){ \
  uint8_t a[16],b[16]={0},z[16];TYPE x,y,q;lx_vec_get(c,ar,aa,16,a);lx_vec_get(c,br,ba,LX_BYTES_##SCALAR_NAME,b); \
  memcpy(&x,a,16);memcpy(&y,b,16);q=SCALAR_PREFIX##_##TAG(x,y);memcpy(z,&q,16);lx_vec_put(c,d,0,16,z);if(zu)lx_vec_zero_upper(c,d);}
LX_DEFINE_BIN(add,ps,lx_ps,LX_PS_ADD,LX_SS,ss)
LX_DEFINE_BIN(sub,ps,lx_ps,LX_PS_SUB,LX_SS,ss)
LX_DEFINE_BIN(mul,ps,lx_ps,LX_PS_MUL,LX_SS,ss)
LX_DEFINE_BIN(div,ps,lx_ps,LX_PS_DIV,LX_SS,ss)
LX_DEFINE_BIN(min,ps,lx_ps,LX_PS_MIN,LX_SS,ss)
LX_DEFINE_BIN(max,ps,lx_ps,LX_PS_MAX,LX_SS,ss)
LX_DEFINE_BIN(add,pd,lx_pd,LX_PD_ADD,LX_SD,sd)
LX_DEFINE_BIN(sub,pd,lx_pd,LX_PD_SUB,LX_SD,sd)
LX_DEFINE_BIN(mul,pd,lx_pd,LX_PD_MUL,LX_SD,sd)
LX_DEFINE_BIN(div,pd,lx_pd,LX_PD_DIV,LX_SD,sd)
LX_DEFINE_BIN(min,pd,lx_pd,LX_PD_MIN,LX_SD,sd)
LX_DEFINE_BIN(max,pd,lx_pd,LX_PD_MAX,LX_SD,sd)
#undef LX_DEFINE_BIN
#define LX_DEFINE_SQRT(SUFFIX,TYPE,PACKED,SCALAR,SCALAR_NAME) \
static inline void lx_sqrt_##SUFFIX##128(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){uint8_t b[16],z[16];TYPE y,q; \
  (void)ar;(void)aa;lx_vec_get(c,br,ba,16,b);memcpy(&y,b,16);q=PACKED(y);memcpy(z,&q,16);lx_vec_put(c,d,0,16,z);if(zu)lx_vec_zero_upper(c,d);} \
static inline void lx_sqrt_##SUFFIX##256(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){uint8_t b[32],z[32]; \
  (void)ar;(void)aa;(void)zu;lx_vec_get(c,br,ba,32,b);for(int h=0;h<2;h++){TYPE y,q;memcpy(&y,b+h*16,16);q=PACKED(y);memcpy(z+h*16,&q,16);}lx_vec_put(c,d,0,32,z);} \
static inline void lx_sqrt_##SCALAR_NAME(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){uint8_t a[16],b[16]={0},z[16];TYPE x,y,q; \
  lx_vec_get(c,ar,aa,16,a);lx_vec_get(c,br,ba,LX_BYTES_##SCALAR_NAME,b);memcpy(&x,a,16);memcpy(&y,b,16);q=SCALAR(x,y);memcpy(z,&q,16);lx_vec_put(c,d,0,16,z);if(zu)lx_vec_zero_upper(c,d);}
LX_DEFINE_SQRT(ps,lx_ps,LX_PS_SQRT,LX_SSQRT,ss)
LX_DEFINE_SQRT(pd,lx_pd,LX_PD_SQRT,LX_DSQRT,sd)
#undef LX_DEFINE_SQRT
#else
/* The portable lane (docs/13 §2.2 item 6): the same packed and scalar names over `lx_vec_fp`,
   which folds MXCSR, honours the rounding mode and reads a scalar's destination bytes from `a`
   and its operand's lane from `b`. A scalar's memory operand over-reads to the 16-byte granule
   the guest memory is read in; the range check fills past the bound with zero, so guests compare
   on the same NAME but the FP semantics are the portable lane's (M5c checks them).
   Each form is one function of its own with `lx_vec_fp` inlined into it: the operation, the
   width and the lane count are constants there, so the lanes are straight-line code and the
   copies fixed-size loads (First Light's story level spent most of a worker in the generic
   call, M7.md §26.7); the call sites stay calls, so the image does not grow by a body each. */
#define LX_LANE static inline __attribute__((noinline))
#define LX_DEFINE_BIN(TAG,OP,SUFFIX,EW,SCALAR_NAME) \
LX_LANE void lx_##TAG##_##SUFFIX##128(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){lx_vec_fp(c,OP,d,ar,aa,br,ba,16,EW,0,zu);} \
LX_LANE void lx_##TAG##_##SUFFIX##256(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){lx_vec_fp(c,OP,d,ar,aa,br,ba,32,EW,0,zu);} \
LX_LANE void lx_##TAG##_##SCALAR_NAME(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){lx_vec_fp(c,OP,d,ar,aa,br,ba,16,EW,1,zu);}
LX_DEFINE_BIN(add,LX_VADD,ps,4,ss)
LX_DEFINE_BIN(sub,LX_VSUB,ps,4,ss)
LX_DEFINE_BIN(mul,LX_VMUL,ps,4,ss)
LX_DEFINE_BIN(div,LX_VDIV,ps,4,ss)
LX_DEFINE_BIN(min,LX_VMIN,ps,4,ss)
LX_DEFINE_BIN(max,LX_VMAX,ps,4,ss)
LX_DEFINE_BIN(add,LX_VADD,pd,8,sd)
LX_DEFINE_BIN(sub,LX_VSUB,pd,8,sd)
LX_DEFINE_BIN(mul,LX_VMUL,pd,8,sd)
LX_DEFINE_BIN(div,LX_VDIV,pd,8,sd)
LX_DEFINE_BIN(min,LX_VMIN,pd,8,sd)
LX_DEFINE_BIN(max,LX_VMAX,pd,8,sd)
#undef LX_DEFINE_BIN
#define LX_DEFINE_SQRT(SUFFIX,EW,SCALAR_NAME) \
LX_LANE void lx_sqrt_##SUFFIX##128(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){lx_vec_fp(c,LX_VSQRT,d,ar,aa,br,ba,16,EW,0,zu);} \
LX_LANE void lx_sqrt_##SUFFIX##256(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){lx_vec_fp(c,LX_VSQRT,d,ar,aa,br,ba,32,EW,0,zu);} \
LX_LANE void lx_sqrt_##SCALAR_NAME(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,int zu){lx_vec_fp(c,LX_VSQRT,d,ar,aa,br,ba,16,EW,1,zu);}
LX_DEFINE_SQRT(ps,4,ss)
LX_DEFINE_SQRT(pd,8,sd)
#undef LX_DEFINE_SQRT
#undef LX_LANE
#endif
"#;
