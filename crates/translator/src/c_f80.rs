/// The portable software 80-bit value the arm64 x87 path computes in (docs/13 §2.2 item 3).
/// On x86 the whole file is skipped: `LX_NATIVE_X86` keeps the hardware `long double` path.
/// `lx_f80` is the on-disk 10-byte layout, `se = sign<<15 | exponent15`, `sig` the significand
/// with the explicit integer bit. Arithmetic runs on a 256-bit magnitude with an integer exponent
/// and rounds to 64 bits under the guest's rounding mode (verified against SoftFloat `extF80`,
/// test-only, D-M16). Rounding modes: 0 nearest, 1 toward -inf, 2 toward +inf, 3 toward zero.
pub const F80_HEADER: &str = r#"
#if !defined(LX_NATIVE_X86)
typedef unsigned __int128 lx_u128;
typedef struct lx_f80 { uint64_t sig; uint16_t se; } lx_f80;
enum { LX_F80_NEAR, LX_F80_MIN, LX_F80_MAX, LX_F80_TRUNC };
static inline int lx_f80_exp(lx_f80 a){return a.se&0x7fff;}
static inline int lx_f80_sign(lx_f80 a){return(a.se>>15)&1;}
static inline int lx_f80_is_nan(lx_f80 a){return lx_f80_exp(a)==0x7fff&&(a.sig&0x7fffffffffffffffull)!=0;}
static inline int lx_f80_is_inf(lx_f80 a){return lx_f80_exp(a)==0x7fff&&(a.sig&0x7fffffffffffffffull)==0;}
static inline int lx_f80_is_zero(lx_f80 a){return lx_f80_exp(a)==0&&a.sig==0;}
static inline int lx_f80_is_finite(lx_f80 a){return lx_f80_exp(a)!=0x7fff;}
static inline int lx_f80_is_snan(lx_f80 a){return lx_f80_exp(a)==0x7fff&&(a.sig&0x7fffffffffffffffull)!=0&&!(a.sig>>63);}
static inline lx_f80 lx_f80_nan(int sign,uint64_t payload){lx_f80 z;z.sig=payload|0xc000000000000000ull;z.se=(uint16_t)((sign<<15)|0x7fff);return z;}
static inline lx_f80 lx_f80_inf(int sign){lx_f80 z;z.sig=0x8000000000000000ull;z.se=(uint16_t)((sign<<15)|0x7fff);return z;}
static inline lx_f80 lx_f80_zero(int sign){lx_f80 z;z.sig=0;z.se=(uint16_t)(sign<<15);return z;}
static inline lx_f80 lx_f80_neg(lx_f80 a){a.se^=0x8000;return a;}
static inline lx_f80 lx_f80_abs(lx_f80 a){a.se&=0x7fff;return a;}
static inline lx_f80 lx_f80_quiet(lx_f80 a){a.sig|=0x4000000000000000ull;return a;}
static inline lx_f80 lx_f80_propagate(lx_f80 a,lx_f80 b){
  if(lx_f80_is_nan(a)&&lx_f80_is_nan(b)){int an=(a.sig>>63)!=0,bn=(b.sig>>63)!=0;
    if(an!=bn)return lx_f80_quiet(an?a:b);return lx_f80_quiet(a.sig>=b.sig?a:b);}
  return lx_f80_quiet(lx_f80_is_nan(a)?a:b);}
/* sign, integer-bit exponent e (value = m*2^(e-63), m bit63 set), m */
typedef struct lx_f80_canon { int sign,e; uint64_t m; } lx_f80_canon;
static inline lx_f80_canon lx_f80_canon_of(lx_f80 a){lx_f80_canon c;c.sign=lx_f80_sign(a);c.m=a.sig;
  c.e=lx_f80_exp(a)?lx_f80_exp(a)-16383:-16382;while(c.m&&!(c.m>>63)){c.m<<=1;c.e--;}return c;}
static inline int lx_f80_msb64(uint64_t x){return x?63-__builtin_clzll(x):-1;}
static inline int lx_f80_msb128(lx_u128 x){uint64_t h=(uint64_t)(x>>64),l=(uint64_t)x;return h?64+lx_f80_msb64(h):lx_f80_msb64(l);}
static inline int lx_f80_bit(uint64_t m,int p){return(p>=0&&p<64)?(int)((m>>p)&1):0;}
static inline uint64_t lx_f80_round64(uint64_t s,int rb,int sticky,int rc,int sign,int*inex){int up=0;
  switch(rc){case LX_F80_NEAR:up=rb&&(sticky||(s&1));break;case LX_F80_MIN:up=sign&&(rb||sticky);break;
    case LX_F80_MAX:up=!sign&&(rb||sticky);break;default:break;}*inex=rb||sticky;return up?s+1:s;}
/* value = m*2^(e-127), m bit127 set (or m==0 with a nonzero sticky for a tiny value). */
static inline lx_f80 lx_f80_pack(int sign,int e,lx_u128 m,int sticky,int rc,uint16_t*st){
  lx_f80 z;z.sig=0;z.se=(uint16_t)(sign<<15);if(!m&&!sticky)return z;
  int E=m?e+16383:0;
  if(E>=0x7fff){*st|=8|32;int inf=rc==LX_F80_NEAR||(rc==LX_F80_MAX&&!sign)||(rc==LX_F80_MIN&&sign);
    z.sig=inf?0x8000000000000000ull:0xffffffffffffffffull;z.se=(uint16_t)((sign<<15)|(inf?0x7fff:0x7ffe));return z;}
  if(E<=0){int shift=65-E,inex=0;uint64_t s;int rb=0,sb=1;
    if(m){if(shift<128){s=(uint64_t)(m>>shift);rb=(int)((m>>(shift-1))&1);sb=(m&(((lx_u128)1<<(shift-1))-1))!=0;}
      else if(shift==128){s=0;rb=(int)((m>>127)&1);sb=(m&(((lx_u128)1<<127)-1))!=0;}else{s=0;rb=0;sb=1;}}else s=0;sb|=sticky;
    uint64_t r=lx_f80_round64(s,rb,sb,rc,sign,&inex);
    if(r>>63){if(inex)*st|=32|16;z.sig=r;z.se=(uint16_t)((sign<<15)|1);return z;}
    if(inex)*st|=32|16;z.sig=r;return z;}
  uint64_t s=(uint64_t)(m>>64);int rb=(int)((m>>63)&1);int sb=((m&(((lx_u128)1<<63)-1))!=0)||sticky;int inex;
  uint64_t r=lx_f80_round64(s,rb,sb,rc,sign,&inex);if(r<s){r=0x8000000000000000ull;E++;}
  if(E>=0x7fff){*st|=8|32;int inf=rc==LX_F80_NEAR||(rc==LX_F80_MAX&&!sign)||(rc==LX_F80_MIN&&sign);
    z.sig=inf?0x8000000000000000ull:0xffffffffffffffffull;z.se=(uint16_t)((sign<<15)|(inf?0x7fff:0x7ffe));return z;}
  if(inex)*st|=32;z.sig=r;z.se=(uint16_t)((sign<<15)|E);return z;}
static inline lx_f80 lx_f80_pack_canon(int sign,int e,uint64_t m,int sticky,int rc,uint16_t*st){
  return lx_f80_pack(sign,e,(lx_u128)m<<64,sticky,rc,st);}
/* Normalise a 256-bit magnitude w = hi*2^128+lo, value = w*2^(e-255), to (e', m) with m bit127 set. */
static inline void lx_f80_norm(int e,lx_u128 hi,lx_u128 lo,int extra,int*eo,lx_u128*mo,int*so){
  if(!hi&&!lo){*eo=e;*mo=0;*so=extra?1:0;return;}
  int p=hi?128+lx_f80_msb128(hi):lx_f80_msb128(lo);
  if(p<127){*mo=lo<<(127-p);*so=extra?1:0;}
  else{int s=p-127,st=extra?1:0;lx_u128 m;
    if(s==0)m=lo;else if(s==128){m=hi;st|=(lo!=0);}
    else{m=(lo>>s)|(hi<<(128-s));st|=(lo&(((lx_u128)1<<s)-1))!=0;}*mo=m;*so=st;}
  *eo=e+p-255;}
static inline void lx_f80_add256(lx_u128 ah,lx_u128 al,lx_u128 bh,lx_u128 bl,lx_u128*rh,lx_u128*rl,int*carry){
  lx_u128 s=ah+bh;int c2=s<ah;*rl=al+bl;int c1=*rl<al;*rh=s+c1;*carry=c2|(*rh<s);}
static inline void lx_f80_sub256(lx_u128 ah,lx_u128 al,lx_u128 bh,lx_u128 bl,lx_u128*rh,lx_u128*rl,int*borrow){
  lx_u128 d=ah-bh;int b2=ah<bh;*rl=al-bl;int b1=al<bl;*rh=d-b1;*borrow=b2|(d<b1);}
static inline lx_f80 lx_f80_addsub(lx_f80_canon ca,lx_f80_canon cb,int rc,uint16_t*st){
  if(ca.m==0&&cb.m==0)return lx_f80_zero(ca.sign==cb.sign?ca.sign:(rc==LX_F80_MIN));
  if(ca.m==0){int e,s;lx_u128 m;lx_f80_norm(cb.e,(lx_u128)cb.m<<64,0,0,&e,&m,&s);return lx_f80_pack(cb.sign,e,m,0,rc,st);}
  if(cb.m==0){int e,s;lx_u128 m;lx_f80_norm(ca.e,(lx_u128)ca.m<<64,0,0,&e,&m,&s);return lx_f80_pack(ca.sign,e,m,0,rc,st);}
  int sa=ca.sign,sb=cb.sign;
  if(ca.e<cb.e||(ca.e==cb.e&&ca.m<cb.m)){lx_f80_canon t=ca;ca=cb;cb=t;int u=sa;sa=sb;sb=u;}
  int E=ca.e,d=ca.e-cb.e,sticky=0;
  lx_u128 wh=(lx_u128)ca.m<<64,bh=(lx_u128)cb.m<<64,bl=0;
  if(d>=256){sticky=cb.m!=0;bh=0;bl=0;}
  else if(d>=128){int k=d-128;sticky=((bh&(((lx_u128)1<<k)-1)))!=0;bl=bh>>k;bh=0;}
  else if(d>0){bl=bh<<(128-d);bh>>=d;}
  lx_u128 rh,rl;int sign,extra=0;
  if(sa==sb){int carry;lx_f80_add256(wh,0,bh,bl,&rh,&rl,&carry);sign=sa;
    if(carry){extra=(int)(rl&1);rl=(rl>>1)|(rh<<127);rh=(rh>>1)|((lx_u128)1<<127);E++;}}
  else{int borrow;lx_f80_sub256(wh,0,bh,bl,&rh,&rl,&borrow);sign=sa;
    if(sticky){if(rl==0)rh--;rl--;}}
  int e2,s2;lx_u128 m2;lx_f80_norm(E,rh,rl,sticky|extra,&e2,&m2,&s2);
  if(!m2&&!s2&&sa!=sb)sign=rc==LX_F80_MIN?1:0;
  return lx_f80_pack(sign,e2,m2,s2,rc,st);}
static inline lx_f80 lx_f80_add(lx_f80 a,lx_f80 b,int rc,uint16_t*st){
  if(lx_f80_is_nan(a)||lx_f80_is_nan(b))return lx_f80_propagate(a,b);
  if(lx_f80_is_inf(a)||lx_f80_is_inf(b)){
    if(lx_f80_is_inf(a)&&lx_f80_is_inf(b)&&lx_f80_sign(a)!=lx_f80_sign(b)){*st|=1;return lx_f80_nan(0,0);}
    return lx_f80_is_inf(a)?a:b;}
  return lx_f80_addsub(lx_f80_canon_of(a),lx_f80_canon_of(b),rc,st);}
static inline lx_f80 lx_f80_sub(lx_f80 a,lx_f80 b,int rc,uint16_t*st){
  if(lx_f80_is_nan(a)||lx_f80_is_nan(b))return lx_f80_propagate(a,b);
  if(lx_f80_is_inf(a)||lx_f80_is_inf(b)){
    if(lx_f80_is_inf(a)&&lx_f80_is_inf(b)&&lx_f80_sign(a)==lx_f80_sign(b)){*st|=1;return lx_f80_nan(0,0);}
    return lx_f80_is_inf(a)?a:lx_f80_neg(b);}
  lx_f80_canon cb=lx_f80_canon_of(b);cb.sign^=1;
  return lx_f80_addsub(lx_f80_canon_of(a),cb,rc,st);}
#endif
"#;
