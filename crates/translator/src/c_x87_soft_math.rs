/// The arm64 `#else` of `c_x87_math.rs`: sqrt/scale/extract/remainder on software `lx_f80`, and
/// `fsin`/`fsincos` computed in host double (no x87 transcendental oracle exists; neither form is
/// on the census — docs/13 §2.4). `fxtract`'s quotient bits are x87 C0/C1/C3.
pub const X87_SOFT_MATH_HEADER: &str = r#"
#if !defined(LX_NATIVE_X86)
#define LX_X87_CONSTANT(NAME,SIG,SE) ((lx_f80){SIG,SE})
static inline void lx_x87_sqrt(Cpu*c){uint16_t st=0;lx_f80 r=lx_f80_sqrt(lx_x87_get(c,0),lx_x87_rc(c),&st);
  c->x87.status|=st&0x3d;lx_x87_set(c,0,r);}
static inline void lx_x87_scale(Cpu*c){uint16_t st=0;
  lx_x87_set(c,0,lx_f80_scale(lx_x87_get(c,0),lx_x87_get(c,1),&st));c->x87.status|=st&0x3d;}
static inline void lx_x87_extract(Cpu*c){uint16_t st=0;lx_f80 s,e;
  lx_f80_extract(lx_x87_get(c,0),&s,&e,&st);c->x87.status|=st&0x3d;lx_x87_set(c,0,e);lx_x87_push(c,s);}
static inline void lx_x87_remainder(Cpu*c,int nearest){uint16_t st=0;int q3=0;
  lx_f80 r=lx_f80_rem(lx_x87_get(c,0),lx_x87_get(c,1),lx_x87_rc(c),nearest,&st,&q3);
  c->x87.status=(uint16_t)((c->x87.status&~0x4700)|(q3&1?0x200:0)|(q3&2?0x4000:0)|(q3&4?0x100:0)|(st&0x3d));
  lx_x87_set(c,0,r);}
static inline void lx_x87_trig(double x,double*sine,double*cosine){
  if(cosine){*sine=sin(x);*cosine=cos(x);}else *sine=sin(x);}
static inline void lx_x87_sine(Cpu*c,int both){uint16_t st=0;lx_f80 a=lx_x87_get(c,0);
  int far=lx_f80_is_finite(a)&&!lx_f80_is_zero(a)&&lx_f80_canon_of(a).e>=63;
  c->x87.status=(uint16_t)((c->x87.status&~0x400)|(far?0x400:0));if(far)return;
  uint64_t xb=lx_f80_to_ieee(a,LX_F80_NEAR,&st,64);double x;memcpy(&x,&xb,8);
  double sine=sin(x),cosine=both?cos(x):0;
  uint64_t sb,cb;memcpy(&sb,&sine,8);memcpy(&cb,&cosine,8);
  lx_x87_set(c,0,lx_f80_from_ieee(sb,64));if(both)lx_x87_push(c,lx_f80_from_ieee(cb,64));}
#endif
"#;
