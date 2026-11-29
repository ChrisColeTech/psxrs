pub const FMA_FAST_HEADER: &str = r#"
#if defined(LX_NATIVE_X86)
#define LX_FMA_ATTR __attribute__((target("fma"),always_inline))
#define LX_FMA_132(I,d,b,v) I(d,v,b)
#define LX_FMA_213(I,d,b,v) I(d,b,v)
#define LX_FMA_231(I,d,b,v) I(b,v,d)
#define LX_DEFINE_FMA(TAG,FORM,SUFFIX,SCALAR,TYPE,PACKED_I,SCALAR_I,MERGE) \
LX_FMA_ATTR static void lx_##TAG##FORM##_##SUFFIX##128(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  uint8_t db[16],bb[16],vb[16],z[16];TYPE x,y,w,q;lx_vec_get(c,d,0,16,db);lx_vec_get(c,br,ba,16,bb);lx_vec_get(c,vr,va,16,vb); \
  memcpy(&x,db,16);memcpy(&y,bb,16);memcpy(&w,vb,16);q=LX_FMA_##FORM(PACKED_I,x,y,w);memcpy(z,&q,16);lx_vec_put(c,d,0,16,z);lx_vec_zero_upper(c,d);} \
LX_FMA_ATTR static void lx_##TAG##FORM##_##SUFFIX##256(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  uint8_t db[32],bb[32],vb[32],z[32];lx_vec_get(c,d,0,32,db);lx_vec_get(c,br,ba,32,bb);lx_vec_get(c,vr,va,32,vb); \
  for(int h=0;h<2;h++){TYPE x,y,w,q;memcpy(&x,db+h*16,16);memcpy(&y,bb+h*16,16);memcpy(&w,vb+h*16,16); \
  q=LX_FMA_##FORM(PACKED_I,x,y,w);memcpy(z+h*16,&q,16);}lx_vec_put(c,d,0,32,z);} \
LX_FMA_ATTR static void lx_##TAG##FORM##_##SCALAR(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){ \
  uint8_t db[16],bb[16],vb[16],z[16];TYPE x,y,w,q;lx_vec_get(c,d,0,16,db);lx_vec_get(c,br,ba,16,bb);lx_vec_get(c,vr,va,16,vb); \
  memcpy(&x,db,16);memcpy(&y,bb,16);memcpy(&w,vb,16);q=MERGE(x,LX_FMA_##FORM(SCALAR_I,x,y,w));memcpy(z,&q,16);lx_vec_put(c,d,0,16,z);lx_vec_zero_upper(c,d);}
#define LX_DEFINE_FMA_FORMS(TAG,PI,SI,PDI,SDI) \
LX_DEFINE_FMA(TAG,132,ps,ss,__m128,PI,SI,_mm_move_ss) LX_DEFINE_FMA(TAG,213,ps,ss,__m128,PI,SI,_mm_move_ss) LX_DEFINE_FMA(TAG,231,ps,ss,__m128,PI,SI,_mm_move_ss) \
LX_DEFINE_FMA(TAG,132,pd,sd,__m128d,PDI,SDI,_mm_move_sd) LX_DEFINE_FMA(TAG,213,pd,sd,__m128d,PDI,SDI,_mm_move_sd) LX_DEFINE_FMA(TAG,231,pd,sd,__m128d,PDI,SDI,_mm_move_sd)
LX_DEFINE_FMA_FORMS(fmadd,_mm_fmadd_ps,_mm_fmadd_ss,_mm_fmadd_pd,_mm_fmadd_sd)
LX_DEFINE_FMA_FORMS(fmsub,_mm_fmsub_ps,_mm_fmsub_ss,_mm_fmsub_pd,_mm_fmsub_sd)
LX_DEFINE_FMA_FORMS(fnmadd,_mm_fnmadd_ps,_mm_fnmadd_ss,_mm_fnmadd_pd,_mm_fnmadd_sd)
LX_DEFINE_FMA_FORMS(fnmsub,_mm_fnmsub_ps,_mm_fnmsub_ss,_mm_fnmsub_pd,_mm_fnmsub_sd)
#undef LX_DEFINE_FMA_FORMS
#undef LX_DEFINE_FMA
#else
#define LX_DEFINE_FMA_FALLBACK(TAG,FORM,SUFFIX,SCALAR,KIND,EW) \
static inline void lx_##TAG##FORM##_##SUFFIX##128(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){lx_vec_fma(c,KIND,FORM,d,br,ba,vr,va,16,EW,0);} \
static inline void lx_##TAG##FORM##_##SUFFIX##256(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){lx_vec_fma(c,KIND,FORM,d,br,ba,vr,va,32,EW,0);} \
static inline void lx_##TAG##FORM##_##SCALAR(Cpu*c,int d,int br,uint64_t ba,int vr,uint64_t va){lx_vec_fma(c,KIND,FORM,d,br,ba,vr,va,16,EW,1);}
#define LX_DEFINE_FMA_FALLBACK_FORMS(TAG,KIND) \
LX_DEFINE_FMA_FALLBACK(TAG,132,ps,ss,KIND,4) LX_DEFINE_FMA_FALLBACK(TAG,213,ps,ss,KIND,4) LX_DEFINE_FMA_FALLBACK(TAG,231,ps,ss,KIND,4) \
LX_DEFINE_FMA_FALLBACK(TAG,132,pd,sd,KIND,8) LX_DEFINE_FMA_FALLBACK(TAG,213,pd,sd,KIND,8) LX_DEFINE_FMA_FALLBACK(TAG,231,pd,sd,KIND,8)
LX_DEFINE_FMA_FALLBACK_FORMS(fmadd,0)
LX_DEFINE_FMA_FALLBACK_FORMS(fmsub,2)
LX_DEFINE_FMA_FALLBACK_FORMS(fnmadd,1)
LX_DEFINE_FMA_FALLBACK_FORMS(fnmsub,3)
#undef LX_DEFINE_FMA_FALLBACK_FORMS
#undef LX_DEFINE_FMA_FALLBACK
#endif
"#;
