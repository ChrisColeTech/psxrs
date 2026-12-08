/// Software 80-bit conversions to and from float, double and integers (docs/13 §2.2 item 3).
/// Empty on x86.
pub const F80_CONVERT_HEADER: &str = r#"
#if !defined(LX_NATIVE_X86)
/* The integer part, the round bit, and whether lower bits are nonzero. */
static inline void lx_f80_split(lx_f80_canon ca,uint64_t*ip,int*rb,int*stb){
  int e=ca.e;if(ca.m==0){*ip=0;*rb=0;*stb=0;return;}
  if(e<0){int d=63-e;*ip=0;*rb=lx_f80_bit(ca.m,d-1);
    *stb=(d-1<64)?((ca.m&(((uint64_t)1<<(d-1))-1))!=0):1;}
  else if(e>63){*ip=~(uint64_t)0;*rb=0;*stb=0;}
  else{*ip=ca.m>>(63-e);*rb=lx_f80_bit(ca.m,62-e);
    *stb=(62-e>0)?((ca.m&(((uint64_t)1<<(62-e))-1))!=0):0;}}
static inline uint64_t lx_f80_to_ieee(lx_f80 a,int rc,uint16_t*st,int bits){
  int sign=lx_f80_sign(a),prec=bits==32?24:53,bias=bits==32?127:1023,expbits=bits-prec,fracbits=prec-1;
  uint64_t sb=(uint64_t)sign<<(bits-1),maxe=((uint64_t)1<<expbits)-1;
  if(lx_f80_is_nan(a))return sb|(maxe<<fracbits)|((uint64_t)1<<fracbits);
  if(lx_f80_is_inf(a))return sb|(maxe<<fracbits);
  if(lx_f80_is_zero(a))return sb;
  lx_f80_canon ca=lx_f80_canon_of(a);int e=ca.e,l=e-fracbits,minl=1-bias-fracbits;
  if(l<minl)l=minl;int sh=(e-63)-l;uint64_t units=0;int rb=0,stb=0;
  if(sh>=0)units=ca.m<<sh;
  else if(sh>-64){int d=-sh;units=ca.m>>d;rb=lx_f80_bit(ca.m,d-1);stb=(ca.m&(((uint64_t)1<<(d-1))-1))!=0;}
  else{units=0;rb=lx_f80_bit(ca.m,-sh-1);stb=(-sh-1<64)?((ca.m&(((uint64_t)1<<(-sh-1))-1))!=0):1;}
  int inex;uint64_t r=lx_f80_round64(units,rb,stb,rc,sign,&inex);
  if(r>>prec){r>>=1;l++;}
  if(!r){if(inex)*st|=32|16;return sb;}
  if(!(r>>fracbits)){if(inex)*st|=32|16;return sb|r;}
  int E=l+fracbits+bias;
  if(E>=(int)maxe){*st|=8|32;int inf=rc==LX_F80_NEAR||(rc==LX_F80_MAX&&!sign)||(rc==LX_F80_MIN&&sign);
    return inf?(sb|(maxe<<fracbits)):(sb|((maxe-1)<<fracbits)|(((uint64_t)1<<fracbits)-1));}
  if(inex)*st|=32;return sb|((uint64_t)E<<fracbits)|(r&(((uint64_t)1<<fracbits)-1));}
static inline lx_f80 lx_f80_from_ieee(uint64_t x,int bits){
  int sign=(int)((x>>(bits-1))&1),prec=bits==32?24:53,bias=bits==32?127:1023;
  int expbits=bits-prec,fracbits=prec-1;uint64_t frac=x&(((uint64_t)1<<fracbits)-1);
  int E=(int)((x>>fracbits)&(((uint64_t)1<<expbits)-1));lx_f80 z;
  if(E==(int)(((uint64_t)1<<expbits)-1)){z.sig=frac?(0xc000000000000000ull|(frac<<(64-prec))):0x8000000000000000ull;
    z.se=(uint16_t)((sign<<15)|0x7fff);return z;}
  if(E==0){if(!frac)return lx_f80_zero(sign);uint64_t m=frac;int e=64-bias-fracbits;
    while(!(m>>63)){m<<=1;e--;}z.sig=m;z.se=(uint16_t)((sign<<15)|(e+16383));return z;}
  uint64_t m=(((uint64_t)1<<fracbits)|frac)<<(64-prec);z.sig=m;
  z.se=(uint16_t)((sign<<15)|(E-bias+16383));return z;}
/* f80 -> a signed integer of `bits`, rounded (or truncated), indefinite on overflow */
static inline uint64_t lx_f80_to_int(lx_f80 a,int rc,int trunc,int bits,uint16_t*st){
  uint64_t maxm=bits>=64?0x8000000000000000ull:((uint64_t)1<<(bits-1)),indet=maxm;
  if(!lx_f80_is_finite(a)){*st|=1;return indet;}
  int sign=lx_f80_sign(a);lx_f80_canon ca=lx_f80_canon_of(a);
  if(ca.e>63){*st|=1;return indet;}
  uint64_t ip;int rb,stb,inex;lx_f80_split(ca,&ip,&rb,&stb);
  uint64_t r=trunc?ip:lx_f80_round64(ip,rb,stb,rc,sign,&inex);
  if(trunc)inex=rb||stb;
  if(r>(sign?maxm:maxm-1)){*st|=1;return indet;}
  if(inex)*st|=32;uint64_t v=sign?(0-r):r;
  return bits>=64?v:(v&(((uint64_t)1<<bits)-1));}
#endif
"#;
