pub const X87_HEADER: &str = r#"
#if defined(LX_NATIVE_X86)
#define lx_x87_real long double
#define LX_X87_ONE 1.0L
#define LX_X87_ZERO 0.0L
static inline int lx_x87_rc(const Cpu*c){return(c->x87.control>>10)&3;}
static inline long double lx_x87_neg(long double x){return -x;}
static inline long double lx_x87_abs(long double x){return fabsl(x);}
static inline long double lx_x87_roundint(Cpu*c,long double x){switch((c->x87.control>>10)&3){
  case 1:return floorl(x);case 2:return ceill(x);case 3:return truncl(x);default:return nearbyintl(x);}}

enum { LX_XADD,LX_XMUL,LX_XSUB,LX_XSUBR,LX_XDIV,LX_XDIVR };
/* The 80-bit value stages through this 16-byte word, never a host `long double` (on arm64 it is
   8 bytes, and the copies are 10). On a host whose long double is not 80-bit the arithmetic below
   still runs in its native precision; the full software 80-bit path is M5c (docs/13 §2.2 item 3). */
typedef union lx_x87_word { long double v; uint8_t bytes[16]; } lx_x87_word;
/* A loaded control word: bits 7 and 13 to 15 read as zero and bit 6 as one. */
static inline uint16_t lx_x87_control(uint64_t v){return(uint16_t)((v&0x1f3f)|0x40);}
static inline int lx_x87_round(const Cpu*c){int mode=(c->x87.control>>10)&3;
  return mode==1?FE_DOWNWARD:mode==2?FE_UPWARD:mode==3?FE_TOWARDZERO:FE_TONEAREST;}
/* The guest's rounding for one x87 operation. On x86 only the x87 control word is changed, and
   only when it differs: fesetround also writes MXCSR, which x87 ignores and is slow to write. */
#if defined(LX_NATIVE_X86)
static inline int lx_x87_enter(const Cpu*c){uint16_t old,now;__asm__ volatile("fnstcw %0":"=m"(old)::"memory");
  now=(uint16_t)((old&~0xc00)|(c->x87.control&0xc00));
  if(now!=old)__asm__ volatile("fldcw %0"::"m"(now):"memory");return old;}
static inline void lx_x87_leave(const Cpu*c,int before){uint16_t old=(uint16_t)before;
  if((old^c->x87.control)&0xc00)__asm__ volatile("fldcw %0"::"m"(old):"memory");}
#else
static inline int lx_x87_enter(const Cpu*c){int old=fegetround();fesetround(lx_x87_round(c));return old;}
static inline void lx_x87_leave(const Cpu*c,int old){(void)c;fesetround(old);}
#endif
static inline uint32_t lx_x87_top(Cpu*c){return(c->x87.status>>11)&7;}
static inline uint32_t lx_x87_slot(Cpu*c,uint32_t i){return(lx_x87_top(c)+i)&7;}
static inline long double lx_x87_get(Cpu*c,uint32_t i){lx_x87_word w;
  memset(&w,0,sizeof w);memcpy(&w.bytes[0],&c->x87.registers[lx_x87_slot(c,i)],10);return w.v;}
static inline void lx_x87_tag(Cpu*c,uint32_t s,uint32_t tag){
  c->x87.tag=(uint16_t)((c->x87.tag&~(3u<<(s*2)))|((tag&3)<<(s*2)));}
static inline void lx_x87_set(Cpu*c,uint32_t i,long double v){uint32_t s=lx_x87_slot(c,i);lx_x87_word w;
  memset(&w,0,sizeof w);w.v=v;memset(&c->x87.registers[s],0,sizeof(X87Register));
  memcpy(&c->x87.registers[s],&w.bytes[0],10);lx_x87_tag(c,s,v==0?1:(isfinite(v)?0:2));}
static inline void lx_x87_push(Cpu*c,long double v){uint32_t top=(lx_x87_top(c)-1)&7;
  c->x87.status=(uint16_t)((c->x87.status&~0x3800)|(top<<11));lx_x87_set(c,0,v);}
static inline void lx_x87_pop(Cpu*c){uint32_t top=lx_x87_top(c);lx_x87_tag(c,top,3);top=(top+1)&7;
  c->x87.status=(uint16_t)((c->x87.status&~0x3800)|(top<<11));}
static inline long double lx_x87_value(const uint8_t*q,uint32_t n,int integer){if(!integer){
    if(n==4){float v;memcpy(&v,q,4);return v;}if(n==8){double v;memcpy(&v,q,8);return v;}
    lx_x87_word w;memset(&w,0,sizeof w);memcpy(&w.bytes[0],q,10);return w.v;}if(n==2){int16_t v;memcpy(&v,q,2);return v;}
  if(n==4){int32_t v;memcpy(&v,q,4);return v;}int64_t v;memcpy(&v,q,8);return(long double)v;}
static inline long double lx_x87_load(Cpu*c,uint64_t a,uint32_t n,int integer){uint8_t q[10]={0};
  if(!lx_range(c,a,n))return 0;lx_guest_read(LX_RESOLVED(c),q,n);return lx_x87_value(q,n,integer);}
/* A memory operand of an arithmetic instruction: unlike a load, it keeps a NaN signaling, and
   the choice between two NaNs depends on that. It is read once. */
static inline long double lx_x87_operand(Cpu*c,uint64_t a,uint32_t n,int integer){
  uint64_t q=lx_load(c,a,n);lx_x87_word w;memset(&w,0,sizeof w);w.v=lx_x87_value((const uint8_t*)&q,n,integer);
  if(integer||!isnan(w.v))return w.v;uint16_t sign=(uint16_t)((q>>(n*8-1)&1)<<15|0x7fff);q=1ull<<63|(n==4?q<<40:q<<11);
  memcpy(&w.bytes[0],&q,8);memcpy(&w.bytes[8],&sign,2);return w.v;}
static inline void lx_x87_store(Cpu*c,uint64_t a,uint32_t n,int integer,int truncate,int pop){
  long double v=lx_x87_get(c,0);if(integer){long double q;if(truncate)q=truncl(v);else switch((c->x87.control>>10)&3){
    case 1:q=floorl(v);break;case 2:q=ceill(v);break;case 3:q=truncl(v);break;default:q=nearbyintl(v);}
    if(n==2){int16_t x=(q>32767||q<-32768||isnan(q))?INT16_MIN:(int16_t)q;lx_store(c,a,2,(uint16_t)x);}
    else if(n==4){int32_t x=(q>2147483647.L||q<-2147483648.L||isnan(q))?INT32_MIN:(int32_t)q;lx_store(c,a,4,(uint32_t)x);}
    else{int64_t x=(q>9223372036854775807.L||q<-9223372036854775808.L||isnan(q))?INT64_MIN:(int64_t)q;lx_store(c,a,8,(uint64_t)x);}
  }else if(n<=8){/* volatile: the rounding happens between the two mode changes */
    volatile long double s=v;int old=lx_x87_enter(c);
    if(n==4){volatile float x=(float)s;float y=x;uint32_t q;memcpy(&q,&y,4);lx_store(c,a,4,q);}
    else{volatile double x=(double)s;double y=x;uint64_t q;memcpy(&q,&y,8);lx_store(c,a,8,q);}lx_x87_leave(c,old);}
  else if(lx_range_write(c,a,10)){lx_x87_word w;memset(&w,0,sizeof w);w.v=v;
    lx_guest_write(LX_RESOLVED(c),w.bytes,10);}if(pop)lx_x87_pop(c);}
static inline long double lx_x87_op(int op,long double a,long double b){switch(op){case LX_XADD:return a+b;
  case LX_XMUL:return a*b;case LX_XSUB:return a-b;case LX_XSUBR:return b-a;case LX_XDIV:return a/b;
  default:return b/a;}}
static inline long double lx_x87_calc(Cpu*c,int op,long double left,long double right){
#if defined(LX_NATIVE_X86) /* feclearexcept and fesetround also clear MXCSR's flags */
  volatile long double x=left,y=right,r;uint16_t raised;int before=lx_x87_enter(c);
  __asm__ volatile("fnclex":::"memory");r=lx_x87_op(op,x,y);
  __asm__ volatile("fnstsw %0":"=m"(raised)::"memory");lx_x87_leave(c,before);
  c->x87.status|=raised&0x3d;return r;
#endif
  volatile long double a=left,b=right,q;int old=fegetround();fesetround(lx_x87_round(c));feclearexcept(FE_ALL_EXCEPT);
  q=lx_x87_op(op,a,b);int e=fetestexcept(FE_ALL_EXCEPT);if(e&FE_INVALID)c->x87.status|=1;
  if(e&FE_DIVBYZERO)c->x87.status|=4;if(e&FE_OVERFLOW)c->x87.status|=8;if(e&FE_UNDERFLOW)c->x87.status|=16;
  if(e&FE_INEXACT)c->x87.status|=32;fesetround(old);return q;}
static inline void lx_x87_arith(Cpu*c,int op,uint32_t d,uint32_t s,int pop){
  lx_x87_set(c,d,lx_x87_calc(c,op,lx_x87_get(c,d),lx_x87_get(c,s)));if(pop)lx_x87_pop(c);}
static inline void lx_x87_compare(Cpu*c,long double a,long double b,int flags,int pop){int u=isnan(a)||isnan(b);
  int z=u||a==b,p=u,carry=u||a<b;if(flags){c->rflags=(c->rflags&~0x8d5ull)|(z?0x40:0)|(p?4:0)|(carry?1:0);}
  else{c->x87.status=(uint16_t)((c->x87.status&~0x4500)|(z?0x4000:0)|(p?0x400:0)|(carry?0x100:0));}
  if(pop)lx_x87_pop(c);}
static inline void lx_emms(Cpu*c){c->x87.tag=0xffff;c->x87.mmx_active=0;}
/* The 28-byte environment; the unused upper halves of its words are stored as ones. */
static inline void lx_x87_env_put(Cpu*c,uint8_t*q){
 /* The tags say what each register in use holds now: a number, zero, or something special. */
 for(uint32_t s=0;s<8;s++)if((c->x87.tag>>(s*2)&3)!=3){X87Register*r=&c->x87.registers[s];uint32_t e=r->exponent_sign&0x7fff;
  lx_x87_tag(c,s,!e&&!r->significand?1:!e||e==0x7fff||!(r->significand>>63)?2:0);}
 memset(q,0,28);memset(q+2,0xff,2);memset(q+6,0xff,2);
 memset(q+10,0xff,2);memset(q+26,0xff,2);memcpy(q,&c->x87.control,2);memcpy(q+4,&c->x87.status,2);memcpy(q+8,&c->x87.tag,2);}
static inline void lx_x87_env_get(Cpu*c,const uint8_t*q){memcpy(&c->x87.control,q,2);
 c->x87.control=lx_x87_control(c->x87.control);memcpy(&c->x87.status,q+4,2);memcpy(&c->x87.tag,q+8,2);}
static inline void lx_x87_env(Cpu*c,uint64_t a,int load){if(!(load?lx_range(c,a,28):lx_range_write(c,a,28)))return;
 uint8_t q[28];uint64_t p=LX_RESOLVED(c);
 if(load){lx_guest_read(p,q,28);lx_x87_env_get(c,q);}else{lx_x87_env_put(c,q);lx_guest_write(p,q,28);}}
/* The saved images hold the registers in stack order: ST0 first. */
static inline void lx_x87_stack(Cpu*c,uint8_t*q,uint32_t step,int load){for(uint32_t i=0;i<8;i++){
 X87Register*r=&c->x87.registers[lx_x87_slot(c,i)];if(load)memcpy(r,q+i*step,10);else memcpy(q+i*step,r,10);}}
static inline void lx_x87_state(Cpu*c,uint64_t a,int load){if(!(load?lx_range(c,a,108):lx_range_write(c,a,108)))return;
 uint8_t q[108];uint64_t p=LX_RESOLVED(c);
 if(load){lx_guest_read(p,q,108);lx_x87_env_get(c,q);lx_x87_stack(c,q+28,10,1);}
 else{lx_x87_env_put(c,q);lx_x87_stack(c,q+28,10,0);lx_guest_write(p,q,108);
  c->x87.control=0x37f;c->x87.status=0;c->x87.tag=0xffff;}}
static inline void lx_fxstate(Cpu*c,uint64_t a,int load){uint8_t q[512]={0};if(!(load?lx_range(c,a,512):lx_range_write(c,a,512)))return;
  if(load){lx_guest_read(LX_RESOLVED(c),q,512);memcpy(&c->x87.control,q,2);memcpy(&c->x87.status,q+2,2);
    uint8_t abr=q[4];c->x87.tag=0;for(int i=0;i<8;i++)if(!(abr&(1u<<i)))c->x87.tag|=(uint16_t)(3u<<(i*2));
    memcpy(&c->mxcsr,q+24,4);lx_mxcsr_load(c);lx_x87_stack(c,q+32,16,1);for(int i=0;i<16;i++)memcpy(c->ymm[i].bytes,q+160+i*16,16);}
  else{memcpy(q,&c->x87.control,2);memcpy(q+2,&c->x87.status,2);for(int i=0;i<8;i++)if(((c->x87.tag>>(i*2))&3)!=3)q[4]|=1u<<i;
    lx_mxcsr_fold(c);memcpy(q+24,&c->mxcsr,4);uint32_t mask=0xffff;memcpy(q+28,&mask,4);lx_x87_stack(c,q+32,16,0);
    for(int i=0;i<16;i++)memcpy(q+160+i*16,c->ymm[i].bytes,16);
    lx_guest_write(LX_RESOLVED(c),q,416);/* the rest is not written */}}
#endif
"#;
