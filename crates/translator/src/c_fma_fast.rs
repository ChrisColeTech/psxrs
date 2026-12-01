/// Fused multiply-add. On x86 each helper is the instruction itself, not an intrinsic: for an
/// intrinsic the compiler picks whichever of the 132, 213 and 231 forms saves a move, and with
/// more than one NaN among the operands the form decides which one the result is.
pub const FMA_FAST_HEADER: &str = r#"
#if defined(LX_NATIVE_X86)
#define LX_FMA_ATTR __attribute__((target("fma"),always_inline))
#define LX_FMA_RUN(OP) __asm__("v" OP " %2,%1,%0":"+x"(x):"x"(y),"x"(w))
#define LX_DEFINE_FMA_PACKED(TAG,FORM,SUFFIX,TYPE) \
LX_FMA_ATTR static void lx_##TAG##FORM##_##SUFFIX##128(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  uint8_t db[16],bb[16],vb[16];TYPE x,y,w;lx_vec_get(c,d,0,16,db);lx_vec_get(c,br,ba,16,bb);lx_vec_get(c,vr,va,16,vb); \
  memcpy(&x,db,16);memcpy(&y,bb,16);memcpy(&w,vb,16);LX_FMA_RUN(#TAG #FORM #SUFFIX); \
  memcpy(db,&x,16);lx_vec_put(c,d,0,16,db);lx_vec_zero_upper(c,d);} \
LX_FMA_ATTR static void lx_##TAG##FORM##_##SUFFIX##256(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  uint8_t db[32],bb[32],vb[32];lx_vec_get(c,d,0,32,db);lx_vec_get(c,br,ba,32,bb);lx_vec_get(c,vr,va,32,vb); \
  for(int h=0;h<2;h++){TYPE x,y,w;memcpy(&x,db+h*16,16);memcpy(&y,bb+h*16,16);memcpy(&w,vb+h*16,16); \
  LX_FMA_RUN(#TAG #FORM #SUFFIX);memcpy(db+h*16,&x,16);}lx_vec_put(c,d,0,32,db);}
#define LX_DEFINE_FMA_SCALAR(TAG,FORM,SUFFIX,TYPE,EW) \
LX_FMA_ATTR static void lx_##TAG##FORM##_##SUFFIX(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  uint8_t db[16],bb[16]={0},vb[16]={0};TYPE x,y,w;lx_vec_get(c,d,0,16,db);lx_vec_get(c,br,ba,EW,bb);lx_vec_get(c,vr,va,EW,vb); \
  memcpy(&x,db,16);memcpy(&y,bb,16);memcpy(&w,vb,16);LX_FMA_RUN(#TAG #FORM #SUFFIX); \
  memcpy(db,&x,16);lx_vec_put(c,d,0,16,db);lx_vec_zero_upper(c,d);}
#else
#define LX_DEFINE_FMA_PACKED(TAG,FORM,SUFFIX,TYPE) \
static inline void lx_##TAG##FORM##_##SUFFIX##128(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  lx_vec_fma(c,LX_KIND_##TAG,FORM,d,br,ba,vr,va,16,LX_EW_##SUFFIX,0);} \
static inline void lx_##TAG##FORM##_##SUFFIX##256(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  lx_vec_fma(c,LX_KIND_##TAG,FORM,d,br,ba,vr,va,32,LX_EW_##SUFFIX,0);}
#define LX_DEFINE_FMA_SCALAR(TAG,FORM,SUFFIX,TYPE,EW) \
static inline void lx_##TAG##FORM##_##SUFFIX(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  lx_vec_fma(c,LX_KIND_##TAG,FORM,d,br,ba,vr,va,16,EW,1);}
enum { LX_EW_ps=4,LX_EW_pd=8 };
/* Bit 0 negates the product and bit 1 the addend; bits 2 and 3 the even or odd lanes' addend. */
enum { LX_KIND_fmadd=0,LX_KIND_fnmadd=1,LX_KIND_fmsub=2,LX_KIND_fnmsub=3,
       LX_KIND_fmaddsub=4,LX_KIND_fmsubadd=8 };
#endif
#define LX_DEFINE_FMA_PACKED_FORMS(TAG) \
LX_DEFINE_FMA_PACKED(TAG,132,ps,__m128) LX_DEFINE_FMA_PACKED(TAG,213,ps,__m128) LX_DEFINE_FMA_PACKED(TAG,231,ps,__m128) \
LX_DEFINE_FMA_PACKED(TAG,132,pd,__m128d) LX_DEFINE_FMA_PACKED(TAG,213,pd,__m128d) LX_DEFINE_FMA_PACKED(TAG,231,pd,__m128d)
#define LX_DEFINE_FMA_FORMS(TAG) LX_DEFINE_FMA_PACKED_FORMS(TAG) \
LX_DEFINE_FMA_SCALAR(TAG,132,ss,__m128,4) LX_DEFINE_FMA_SCALAR(TAG,213,ss,__m128,4) LX_DEFINE_FMA_SCALAR(TAG,231,ss,__m128,4) \
LX_DEFINE_FMA_SCALAR(TAG,132,sd,__m128d,8) LX_DEFINE_FMA_SCALAR(TAG,213,sd,__m128d,8) LX_DEFINE_FMA_SCALAR(TAG,231,sd,__m128d,8)
LX_DEFINE_FMA_FORMS(fmadd)
LX_DEFINE_FMA_FORMS(fmsub)
LX_DEFINE_FMA_FORMS(fnmadd)
LX_DEFINE_FMA_FORMS(fnmsub)
LX_DEFINE_FMA_PACKED_FORMS(fmaddsub)
LX_DEFINE_FMA_PACKED_FORMS(fmsubadd)
"#;
