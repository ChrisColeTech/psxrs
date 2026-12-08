/// Software 80-bit square root, remainder, scale, extract, round-to-integral and compare.
/// Empty on x86 (docs/13 §2.2 item 3).
pub const F80_MATH_HEADER: &str = r#"
#if !defined(LX_NATIVE_X86)
static inline lx_f80 lx_f80_from_u64(int sign,uint64_t v){if(!v)return lx_f80_zero(sign);
  int p=lx_f80_msb64(v);return lx_f80_pack_canon(sign,p,v<<(63-p),0,LX_F80_NEAR,0);}
static inline lx_u128 lx_f80_isqrt192(uint64_t w2,lx_u128 lo,int*remnz){
  lx_u128 root=0,rem=0;
  for(int i=95;i>=0;i--){uint64_t pair=(2*i>=128)?(w2>>(2*i-128))&3:(uint64_t)((lo>>(2*i))&3);
    rem=(rem<<2)|pair;lx_u128 cand=(root<<2)|1;
    if(rem>=cand){rem-=cand;root=(root<<1)|1;}else root<<=1;}
  *remnz=rem!=0;return root;}
static inline lx_f80 lx_f80_sqrt(lx_f80 a,int rc,uint16_t*st){
  if(lx_f80_is_nan(a))return lx_f80_quiet(a);
  if(lx_f80_is_zero(a))return a;
  if(lx_f80_sign(a)){*st|=1;return lx_f80_nan(1,0);}
  if(lx_f80_is_inf(a))return a;
  lx_f80_canon ca=lx_f80_canon_of(a);int D=ca.e-63,d2,remnz;lx_u128 Mc=ca.m,Tlo;uint64_t Tw2;
  if(D&1){d2=(D-1)/2;Tlo=Mc<<127;Tw2=(uint64_t)(Mc>>1);}
  else{d2=D/2;Tlo=Mc<<126;Tw2=(uint64_t)(Mc>>2);}
  lx_u128 Q=lx_f80_isqrt192(Tw2,Tlo,&remnz);int p=lx_f80_msb128(Q),s=127-p;
  return lx_f80_pack(0,d2+64-s,Q<<s,remnz,rc,st);}
/* a mod b, nearest or truncating, with the integral quotient's low bits in *q3o. */
static inline lx_f80 lx_f80_rem(lx_f80 a,lx_f80 b,int rc,int nearest,uint16_t*st,int*q3o){
  *q3o=0;
  if(lx_f80_is_nan(a)||lx_f80_is_nan(b))return lx_f80_propagate(a,b);
  if(lx_f80_is_inf(a)){*st|=1;return lx_f80_nan(1,0);}
  if(lx_f80_is_inf(b))return a;
  if(lx_f80_is_zero(b)){*st|=1;return lx_f80_nan(1,0);}
  int sa=lx_f80_sign(a);if(lx_f80_is_zero(a))return a;
  lx_f80_canon ca=lx_f80_canon_of(a),cb=lx_f80_canon_of(b);int d=ca.e-cb.e;
  if(d<0){if(d<-1||!(ca.m>cb.m))return a;*q3o=1;lx_u128 diff=((lx_u128)cb.m<<1)-ca.m;int p=lx_f80_msb128(diff);
    return lx_f80_pack(!sa,ca.e-63+p,diff<<(127-p),0,rc,st);}
  lx_u128 A=ca.m,B=cb.m,rem=0,q3=0;
  for(int k=63;k>=0;k--){rem=(rem<<1)|((A>>k)&1);if(rem>=B){rem-=B;q3=(q3<<1)|1;}else q3<<=1;}
  for(int j=0;j<d;j++){rem<<=1;if(rem>=B){rem-=B;q3=(q3<<1)|1;}else q3<<=1;}
  q3&=7;lx_u128 mag=rem;int sign=sa;
  if(nearest){lx_u128 twice=rem<<1;if(twice>B||(twice==B&&(q3&1))){mag=B-rem;sign=!sa;q3=(q3+1)&7;}}
  *q3o=(int)q3;
  if(!mag)return lx_f80_zero(rc==LX_F80_MIN);
  int p=lx_f80_msb128(mag);
  return lx_f80_pack_canon(sign,cb.e+p-63,(uint64_t)mag<<(63-p),0,rc,st);}
/* ST0 * 2^trunc(ST1) (fscale) */
static inline lx_f80 lx_f80_scale(lx_f80 a,lx_f80 b,uint16_t*st){
  if(!lx_f80_is_finite(a)||!lx_f80_is_finite(b)||lx_f80_is_zero(a)||lx_f80_is_zero(b))return a;
  lx_f80_canon ca=lx_f80_canon_of(a);uint16_t dummy=0;
  uint64_t n=lx_f80_to_int(b,LX_F80_TRUNC,1,64,&dummy);int64_t k=(int64_t)n;
  if(k>32767)k=32767;if(k<-32767)k=-32767;
  return lx_f80_pack_canon(ca.sign,ca.e+(int)k,ca.m,0,LX_F80_NEAR,st);}
/* fxtract: *sig in [1,2), *expo the integer exponent */
static inline void lx_f80_extract(lx_f80 a,lx_f80*sig,lx_f80*expo,uint16_t*st){
  if(!lx_f80_is_finite(a)||lx_f80_is_zero(a)){*sig=a;*expo=a;return;}
  lx_f80_canon ca=lx_f80_canon_of(a);
  *sig=lx_f80_pack_canon(0,0,ca.m,0,LX_F80_NEAR,st);*expo=lx_f80_from_u64(ca.sign,(uint64_t)ca.e);}
/* ST0 rounded to an integral 80-bit value (frndint) */
static inline lx_f80 lx_f80_round_int(lx_f80 a,int rc,uint16_t*st){
  if(!lx_f80_is_finite(a))return lx_f80_is_nan(a)?lx_f80_quiet(a):a;
  if(lx_f80_is_zero(a))return a;lx_f80_canon ca=lx_f80_canon_of(a);
  if(ca.e>=63)return a;uint64_t ip;int rb,stb,inex;lx_f80_split(ca,&ip,&rb,&stb);
  uint64_t r=lx_f80_round64(ip,rb,stb,rc,ca.sign,&inex);if(inex)*st|=32;
  return lx_f80_from_u64(ca.sign,r);}
static inline int lx_f80_compare(lx_f80 a,lx_f80 b){
  if(lx_f80_is_nan(a)||lx_f80_is_nan(b))return 2;
  int sa=lx_f80_sign(a),sb=lx_f80_sign(b),za=lx_f80_is_zero(a),zb=lx_f80_is_zero(b);
  if(za&&zb)return 0;if(za)return sb?1:-1;if(zb)return sa?-1:1;
  if(sa!=sb)return sa?-1:1;lx_f80_canon x=lx_f80_canon_of(a),y=lx_f80_canon_of(b);
  int mag=(x.e!=y.e)?(x.e<y.e?-1:1):(x.m<y.m?-1:x.m>y.m?1:0);return sa?-mag:mag;}
#endif
"#;
