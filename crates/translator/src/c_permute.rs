pub const PERMUTE_HEADER: &str = r#"
enum { LX_SHUFPS, LX_SHUFPD, LX_PSHUFD, LX_PSHUFLW, LX_PSHUFHW, LX_PSHUFB,
       LX_UNPACK_LO, LX_UNPACK_HI };
static inline void lx_vec_shuffle(Cpu*c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                  uint32_t n,uint32_t ew,uint32_t imm,int zu) {
  uint8_t a[32],b[32],z[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);memset(z,0,n);
  for(uint32_t base=0;base<n;base+=16) {
    if(op==LX_SHUFPS) for(uint32_t j=0;j<4;j++) memcpy(z+base+j*4,
      (j<2?a:b)+base+(((imm>>(j*2))&3)*4),4);
    else if(op==LX_SHUFPD) for(uint32_t j=0;j<2;j++) memcpy(z+base+j*8,
      (j?b:a)+base+(((imm>>(base/8+j))&1)*8),8);
    else if(op==LX_PSHUFD) for(uint32_t j=0;j<4;j++)
      memcpy(z+base+j*4,a+base+(((imm>>(j*2))&3)*4),4);
    else if(op==LX_PSHUFLW||op==LX_PSHUFHW) { memcpy(z+base,a+base,16);
      uint32_t q=op==LX_PSHUFHW?8:0;for(uint32_t j=0;j<4;j++)
      memcpy(z+base+q+j*2,a+base+q+(((imm>>(j*2))&3)*2),2); }
    else if(op==LX_PSHUFB) for(uint32_t j=0;j<16;j++)
      z[base+j]=(b[base+j]&0x80)?0:a[base+(b[base+j]&15)];
    else { uint32_t half=16/(2*ew),start=op==LX_UNPACK_HI?half:0;
      for(uint32_t j=0;j<half;j++){memcpy(z+base+j*2*ew,a+base+(start+j)*ew,ew);
        memcpy(z+base+(j*2+1)*ew,b+base+(start+j)*ew,ew);} }
  } lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);
}
static inline void lx_vec_blend(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                uint32_t n,uint32_t ew,uint32_t mask,int variable,int zu) {
  uint8_t a[32],b[32],z[32],m[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);
  if(variable)lx_vec_get(c,mask,0,n,m);for(uint32_t i=0;i<n/ew;i++){
    /* Only the word blend repeats its immediate in the upper half. */
    int pick=variable?(m[(i+1)*ew-1]&0x80):((mask>>(i%8))&1);
    memcpy(z+i*ew,(pick?b:a)+i*ew,ew);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);
}
/* A vector shift's count is its source's whole low quadword; any past the width act alike. */
static inline uint32_t lx_shift_count(uint64_t q){return q>255?255:(uint32_t)q;}
static inline void lx_vec_shift(Cpu*c,int op,int d,int ar,uint64_t aa,uint32_t n,
                                uint32_t ew,uint32_t count,int bytes,int zu) {
  uint8_t a[32],z[32];lx_vec_get(c,ar,aa,n,a);memset(z,0,n);
  if(bytes){count=count>16?16:count;for(uint32_t base=0;base<n;base+=16)
    for(uint32_t i=0;i<16-count;i++)z[base+(op?i:i+count)]=a[base+(op?i+count:i)];}
  else for(uint32_t i=0;i<n;i+=ew){uint64_t x=0,r=0;memcpy(&x,a+i,ew);uint32_t bits=ew*8;
    if(count<bits){if(op==0)r=x<<count;else if(op==1)r=x>>count;else{
      int64_t s=(int64_t)(x<<(64-bits))>>(64-bits);r=(uint64_t)(s>>count);}}
    else if(op==2){int64_t s=(int64_t)(x<<(64-bits))>>(64-bits);r=s<0?UINT64_MAX:0;}
    memcpy(z+i,&r,ew);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);
}
static inline int lx_cmp_truth(double a,double b,uint32_t p) {
  int u=isnan(a)||isnan(b);switch(p&15){case 0:return !u&&a==b;case 1:return !u&&a<b;
  case 2:return !u&&a<=b;case 3:return u;case 4:return u||a!=b;case 5:return u||a>=b;
  case 6:return u||a>b;case 7:return !u;case 8:return u||a==b;case 9:return u||a<b;
  case 10:return u||a<=b;case 11:return 0;case 12:return !u&&a!=b;case 13:return !u&&a>=b;
  case 14:return !u&&a>b;default:return 1;}}
/* On x86 the eight predicates that SSE has are the instruction itself, so `pred` must be a
   literal. AVX's other 24 stay in C, which does not need a host with AVX; their flags can differ. */
#if defined(LX_NATIVE_X86)
#define LX_COMPARE(OP,PRED,h) {__m128 x,y;memcpy(&x,z+(h),16);memcpy(&y,b+(h),16); \
  __asm__ volatile(OP " $" #PRED ",%1,%0":"+x"(x):"x"(y));memcpy(z+(h),&x,16);}
#define lx_vec_compare(c,d,ar,aa,br,ba,n,ew,scalar,pred,zu) {if((pred)<8){uint8_t b[32]={0},z[32]; \
  lx_vec_get(c,ar,aa,n,z);lx_vec_get(c,br,ba,(scalar)?(ew):(n),b); \
  if((scalar)&&(ew)==4)LX_COMPARE("cmpss",pred,0) else if(scalar)LX_COMPARE("cmpsd",pred,0) \
  else for(uint32_t h=0;h<(n);h+=16){if((ew)==4)LX_COMPARE("cmpps",pred,h) else LX_COMPARE("cmppd",pred,h)} \
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);} \
  else lx_vec_compare_any(c,d,ar,aa,br,ba,n,ew,scalar,pred,zu);}
#else
#define lx_vec_compare lx_vec_compare_any
#endif
static inline void lx_vec_compare_any(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                  uint32_t n,uint32_t ew,uint32_t scalar,uint32_t pred,int zu){
  uint8_t a[32],b[32],z[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,scalar?ew:n,b);memcpy(z,a,n);
  uint32_t lanes=scalar?1:n/ew;for(uint32_t i=0;i<lanes;i++){int q,u,sn=0;if(ew==4){float x,y;uint32_t xb,yb;
    memcpy(&x,a+i*4,4);memcpy(&y,b+i*4,4);memcpy(&xb,&x,4);memcpy(&yb,&y,4);q=lx_cmp_truth(x,y,pred);u=isnan(x)||isnan(y);
    sn=((xb&0x7f800000u)==0x7f800000u&&(xb&0x3fffffu))||((yb&0x7f800000u)==0x7f800000u&&(yb&0x3fffffu));}
    else{double x,y;uint64_t xb,yb;memcpy(&x,a+i*8,8);memcpy(&y,b+i*8,8);memcpy(&xb,&x,8);memcpy(&yb,&y,8);
    q=lx_cmp_truth(x,y,pred);u=isnan(x)||isnan(y);sn=((xb&0x7ff0000000000000ull)==0x7ff0000000000000ull&&(xb&0x7ffffffffffffull))||
    ((yb&0x7ff0000000000000ull)==0x7ff0000000000000ull&&(yb&0x7ffffffffffffull));}
    int signaling=pred<16?((pred&3)==1||(pred&3)==2):((pred&3)==0||(pred&3)==3);if(sn||(u&&signaling))c->mxcsr|=1;
    uint64_t bits=q?UINT64_MAX:0;memcpy(z+i*ew,&bits,ew);}lx_vec_put(c,d,0,n,z);
  if(zu)lx_vec_zero_upper(c,d);}
/* On x86 this is the instruction itself: in C the compiler may swap an addition's operands, and
   their order decides which of two NaNs is the result. */
static inline void lx_vec_horizontal(Cpu*c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                     uint32_t n,uint32_t ew,int zu){uint8_t a[32],b[32],z[32];
  lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t base=0;base<n;base+=16){
#if defined(LX_NATIVE_X86)
#define LX_HORIZONTAL(T,OP) {T x,y;memcpy(&x,a+base,16);memcpy(&y,b+base,16); \
    __asm__(OP " %1,%0":"+x"(x):"x"(y));memcpy(z+base,&x,16);}
    if(ew==4&&!op)LX_HORIZONTAL(__m128,"haddps") else if(ew==4)LX_HORIZONTAL(__m128,"hsubps")
    else if(!op)LX_HORIZONTAL(__m128d,"haddpd") else LX_HORIZONTAL(__m128d,"hsubpd")
#undef LX_HORIZONTAL
#else
    uint32_t half=8/ew;for(uint32_t j=0;j<half;j++){if(ew==4){float x,y,r;memcpy(&x,a+base+j*8,4);memcpy(&y,a+base+j*8+4,4);
      r=op==0?x+y:x-y;memcpy(z+base+j*4,&r,4);memcpy(&x,b+base+j*8,4);memcpy(&y,b+base+j*8+4,4);
      r=op==0?x+y:x-y;memcpy(z+base+8+j*4,&r,4);}else{double x,y,r;memcpy(&x,a+base,8);memcpy(&y,a+base+8,8);
      r=op==0?x+y:x-y;memcpy(z+base,&r,8);memcpy(&x,b+base,8);memcpy(&y,b+base+8,8);r=op==0?x+y:x-y;memcpy(z+base+8,&r,8);}}
#endif
  }
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
/* Rounds to an integer; `mr` gives a scalar form's other lanes. On x86 this is the instruction
   itself, so `mode` must be a literal. The C library's fesetround clears MXCSR's flags and leaves
   the x87 rounding mode changed, and its nearbyint never reports an inexact result. It also knows
   neither denormals-are-zero nor that a signaling NaN comes out quiet. */
#if defined(LX_NATIVE_X86)
#define LX_ROUND(OP,MODE,h) {__m128 x,y;memcpy(&x,z+(h),16);memcpy(&y,a+(h),16); \
  __asm__ volatile(OP " $" #MODE ",%1,%0":"+x"(x):"x"(y));memcpy(z+(h),&x,16);}
#define lx_vec_round(c,d,mr,sr,sa,n,ew,scalar,mode,zu) {uint8_t a[32]={0},z[32]; \
  lx_vec_get(c,sr,sa,(scalar)?(ew):(n),a);lx_vec_get(c,mr,0,n,z); \
  if((scalar)&&(ew)==4)LX_ROUND("roundss",mode,0) else if(scalar)LX_ROUND("roundsd",mode,0) \
  else for(uint32_t h=0;h<(n);h+=16){if((ew)==4)LX_ROUND("roundps",mode,h) else LX_ROUND("roundpd",mode,h)} \
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
#else
static inline void lx_vec_round(Cpu*c,int d,int mr,int sr,uint64_t sa,uint32_t n,uint32_t ew,uint32_t scalar,uint32_t mode,int zu){
  uint8_t a[32],z[32];lx_vec_get(c,sr,sa,scalar?ew:n,a);lx_vec_get(c,mr,0,n,z);int old=fegetround();int rm=mode&4?lx_round_mode(c->mxcsr):
    ((mode&3)==1?FE_DOWNWARD:(mode&3)==2?FE_UPWARD:(mode&3)==3?FE_TOWARDZERO:FE_TONEAREST);fesetround(rm);
  for(uint32_t i=0;i<(scalar?1:n/ew);i++)if(ew==4){float x;uint32_t q;memcpy(&q,a+i*4,4);
    if((q&0x7fffffffu)>0x7f800000u)q|=0x400000u;else{q=lx_daz_bits32(c,q);memcpy(&x,&q,4);x=nearbyintf(x);memcpy(&q,&x,4);}memcpy(z+i*4,&q,4);}
  else{double x;uint64_t q;memcpy(&q,a+i*8,8);
    if((q&INT64_MAX)>0x7ff0000000000000ull)q|=0x8000000000000ull;else{q=lx_daz_bits64(c,q);memcpy(&x,&q,8);x=nearbyint(x);memcpy(&q,&x,8);}memcpy(z+i*8,&q,8);}
  fesetround(old);lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
#endif
/* `ptest` (ew 1) tests every bit, `vtestps` and `vtestpd` only each lane's sign. */
static inline void lx_vec_test(Cpu*c,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t ew){uint8_t a[32],b[32];
  lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);int z=1,cflag=1;uint8_t m=ew==1?0xff:0x80;
  for(uint32_t i=ew-1;i<n;i+=ew){z&=!(a[i]&b[i]&m);cflag&=!((~a[i])&b[i]&m);}
  c->rflags=(c->rflags&~0x8d5ull)|(z?0x40:0)|(cflag?1:0);}
"#;
