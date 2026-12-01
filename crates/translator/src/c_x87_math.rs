/// The x87 operations beyond plain arithmetic, under the guest's rounding mode. On x86 each runs
/// its own instruction, which also settles infinities, NaNs and partial remainders; the C below
/// `#else` serves the targets that have none.
pub const X87_MATH_HEADER: &str = r#"
#if defined(LX_NATIVE_X86)
#define LX_X87_CONSTANT(OP,VALUE) __extension__({long double v;int old=fegetround(); \
  fesetround(lx_x87_round(c));__asm__ volatile(OP:"=t"(v));fesetround(old);v;})
static inline void lx_x87_sqrt(Cpu*c){long double x=lx_x87_get(c,0);int old=fegetround();
  fesetround(lx_x87_round(c));__asm__ volatile("fsqrt":"+t"(x));fesetround(old);lx_x87_set(c,0,x);}
static inline void lx_x87_scale(Cpu*c){long double x=lx_x87_get(c,0),y=lx_x87_get(c,1);int old=fegetround();
  fesetround(lx_x87_round(c));__asm__ volatile("fscale":"+t"(x):"u"(y));fesetround(old);lx_x87_set(c,0,x);}
static inline void lx_x87_extract(Cpu*c){long double x=lx_x87_get(c,0),s,e;
  __asm__ volatile("fxtract":"=t"(s),"=u"(e):"0"(x));lx_x87_set(c,0,e);lx_x87_push(c,s);}
/* C0, C3 and C1 are the quotient's low bits; C2 says the reduction has to be repeated. */
static inline void lx_x87_remainder(Cpu*c,int nearest){long double x=lx_x87_get(c,0),y=lx_x87_get(c,1);uint16_t s;
  if(nearest)__asm__ volatile("fprem1\n\tfnstsw %1":"+t"(x),"=a"(s):"u"(y));
  else __asm__ volatile("fprem\n\tfnstsw %1":"+t"(x),"=a"(s):"u"(y));
  c->x87.status=(uint16_t)((c->x87.status&~0x4700)|(s&0x4700));lx_x87_set(c,0,x);}
static inline void lx_x87_trig(long double x,long double*sine,long double*cosine){
  if(cosine)__asm__ volatile("fsincos":"=t"(*cosine),"=u"(*sine):"0"(x));
  else __asm__ volatile("fsin":"=t"(*sine):"0"(x));}
#else
#define LX_X87_CONSTANT(OP,VALUE) (VALUE)
static inline void lx_x87_sqrt(Cpu*c){lx_x87_set(c,0,sqrtl(lx_x87_get(c,0)));}
static inline void lx_x87_scale(Cpu*c){
  lx_x87_set(c,0,scalbnl(lx_x87_get(c,0),(int)truncl(lx_x87_get(c,1))));}
static inline void lx_x87_extract(Cpu*c){int e;long double s=frexpl(lx_x87_get(c,0),&e)*2;
  lx_x87_set(c,0,(long double)(e-1));lx_x87_push(c,s);}
/* The reduction is always complete here. */
static inline void lx_x87_remainder(Cpu*c,int nearest){long double a=lx_x87_get(c,0),b=lx_x87_get(c,1);
  long double r=nearest?remainderl(a,b):fmodl(a,b);int64_t q=nearest?lrintl(a/b):(int64_t)(a/b);
  c->x87.status=(uint16_t)((c->x87.status&~0x4700)|(q&1?0x200:0)|(q&2?0x4000:0)|(q&4?0x100:0));
  lx_x87_set(c,0,r);}
static inline void lx_x87_trig(long double x,long double*sine,long double*cosine){
  *sine=sinl(x);if(cosine)*cosine=cosl(x);}
#endif
/* The sine replaces the angle, and `fsincos` pushes the cosine above it. A finite angle of 2^63
   or more only sets C2: nothing is changed or pushed. */
static inline void lx_x87_sine(Cpu*c,int both){long double x=lx_x87_get(c,0),sine=0,cosine=0;
  int far=isfinite(x)&&fabsl(x)>=9223372036854775808.L;
  c->x87.status=(uint16_t)((c->x87.status&~0x400)|(far?0x400:0));if(far)return;
  int old=fegetround();fesetround(lx_x87_round(c));lx_x87_trig(x,&sine,both?&cosine:0);
  fesetround(old);lx_x87_set(c,0,sine);if(both)lx_x87_push(c,cosine);}
"#;
