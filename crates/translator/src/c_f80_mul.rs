/// Software 80-bit multiplication and division (docs/13 §2.2 item 3). Empty on x86.
pub const F80_MUL_HEADER: &str = r#"
#if !defined(LX_NATIVE_X86)
static inline lx_f80 lx_f80_mul(lx_f80 a,lx_f80 b,int rc,uint16_t*st){
  if(lx_f80_is_nan(a)||lx_f80_is_nan(b))return lx_f80_propagate(a,b);
  int sign=lx_f80_sign(a)^lx_f80_sign(b);
  if(lx_f80_is_inf(a)||lx_f80_is_inf(b)){
    if((lx_f80_is_inf(a)&&lx_f80_is_zero(b))||(lx_f80_is_zero(a)&&lx_f80_is_inf(b))){*st|=1;return lx_f80_nan(0,0);}
    return lx_f80_inf(sign);}
  if(lx_f80_is_zero(a)||lx_f80_is_zero(b))return lx_f80_zero(sign);
  lx_f80_canon ca=lx_f80_canon_of(a),cb=lx_f80_canon_of(b);
  lx_u128 P=(lx_u128)ca.m*cb.m;int e=ca.e+cb.e;
  if(!(P>>127))P<<=1;else e+=1;
  return lx_f80_pack(sign,e,P,0,rc,st);}
static inline lx_f80 lx_f80_div(lx_f80 a,lx_f80 b,int rc,uint16_t*st){
  if(lx_f80_is_nan(a)||lx_f80_is_nan(b))return lx_f80_propagate(a,b);
  int sign=lx_f80_sign(a)^lx_f80_sign(b);
  if(lx_f80_is_inf(a)){if(lx_f80_is_inf(b)){*st|=1;return lx_f80_nan(0,0);}return lx_f80_inf(sign);}
  if(lx_f80_is_inf(b))return lx_f80_zero(sign);
  if(lx_f80_is_zero(b)){if(lx_f80_is_zero(a)){*st|=1;return lx_f80_nan(0,0);}*st|=4;return lx_f80_inf(sign);}
  if(lx_f80_is_zero(a))return lx_f80_zero(sign);
  lx_f80_canon ca=lx_f80_canon_of(a),cb=lx_f80_canon_of(b);
  lx_u128 N=(lx_u128)ca.m<<64,q=N/cb.m,rem=N%cb.m,m;int e,rb,sticky;
  if(q>>64){m=q>>1;rb=(int)(q&1);e=ca.e-cb.e;sticky=rem!=0;}
  else{lx_u128 r2=rem<<1;m=q;rb=r2>=cb.m;e=ca.e-cb.e-1;sticky=(r2%cb.m)!=0;}
  return lx_f80_pack(sign,e,(m<<64)|((lx_u128)rb<<63),sticky,rc,st);}
#endif
"#;
