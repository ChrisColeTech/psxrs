/// The x87 operations beyond plain arithmetic on x86, each its own instruction. The arm64
/// `#else` of this file is `c_x87_soft_math.rs` (software `lx_f80`).
pub const X87_MATH_HEADER: &str = r#"
#if defined(LX_NATIVE_X86)
#define LX_X87_CONSTANT(NAME,SIG,SE) __extension__({long double v;int old=lx_x87_enter(c); \
  __asm__ volatile(NAME:"=t"(v));lx_x87_leave(c,old);(void)(SIG);(void)(SE);v;})
static inline void lx_x87_sqrt(Cpu*c){long double x=lx_x87_get(c,0);int old=lx_x87_enter(c);
  __asm__ volatile("fsqrt":"+t"(x));lx_x87_leave(c,old);lx_x87_set(c,0,x);}
static inline void lx_x87_scale(Cpu*c){long double x=lx_x87_get(c,0),y=lx_x87_get(c,1);int old=lx_x87_enter(c);
  __asm__ volatile("fscale":"+t"(x):"u"(y));lx_x87_leave(c,old);lx_x87_set(c,0,x);}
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
/* The sine replaces the angle, and `fsincos` pushes the cosine above it. A finite angle of 2^63
   or more only sets C2: nothing is changed or pushed. */
static inline void lx_x87_sine(Cpu*c,int both){long double x=lx_x87_get(c,0),sine=0,cosine=0;
  int far=isfinite(x)&&fabsl(x)>=9223372036854775808.L;
  c->x87.status=(uint16_t)((c->x87.status&~0x400)|(far?0x400:0));if(far)return;
  int old=lx_x87_enter(c);lx_x87_trig(x,&sine,both?&cosine:0);
  lx_x87_leave(c,old);lx_x87_set(c,0,sine);if(both)lx_x87_push(c,cosine);}
#endif
"#;
