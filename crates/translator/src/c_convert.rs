pub const CONVERT_HEADER: &str = r#"
enum { LX_I32_F32,LX_I32_F64,LX_F32_I32,LX_F64_I32,LX_F32_F64,LX_F64_F32 };
static inline long double lx_round_value(Cpu*c,long double x,int truncate){if(truncate)return truncl(x);
  switch((c->mxcsr>>13)&3){case 1:return floorl(x);case 2:return ceill(x);case 3:return truncl(x);default:return nearbyintl(x);}}
static inline uint64_t lx_vec_to_int(Cpu*c,int sr,uint64_t sa,uint32_t ew,int truncate,uint32_t w){
  uint8_t a[8];long double x;lx_vec_get(c,sr,sa,ew,a);if(ew==4){float q;memcpy(&q,a,4);x=q;}
  else{double q;memcpy(&q,a,8);x=q;}x=lx_round_value(c,x,truncate);if(w==32){int32_t q=!isfinite(x)||x>INT32_MAX||x<INT32_MIN?INT32_MIN:(int32_t)x;
    return(uint32_t)q;}int64_t q=!isfinite(x)||x>(long double)INT64_MAX||x<(long double)INT64_MIN?INT64_MIN:(int64_t)x;
  return(uint64_t)q;}
static inline uint16_t lx_f32_f16(uint32_t x,uint32_t mode) {
  uint32_t s=x>>16&0x8000,e=x>>23&255,m=x&0x7fffff;
  if(e==255)return(uint16_t)(s|(m?(0x7e00|(m>>13)):0x7c00));int32_t ue=(int32_t)e-127;
  if(ue>15)return(uint16_t)(s|0x7c00);if(ue>=-14){uint32_t q=m>>13,r=m&8191,inc=0;
    if(mode==0)inc=r>4096||(r==4096&&(q&1));else if(mode==1)inc=(s&&r);else if(mode==2)inc=(!s&&r);
    q+=inc;if(q==1024){q=0;if(++ue>15)return(uint16_t)(s|0x7c00);}
    return(uint16_t)(s|((uint32_t)(ue+15)<<10)|q);}
  if(ue>=-25){m|=0x800000;uint32_t shift=(uint32_t)(-ue-1),q=m>>shift;
    uint32_t r=m&((1u<<shift)-1),half=1u<<(shift-1),inc=0;
    if(mode==0)inc=r>half||(r==half&&(q&1));else if(mode==1)inc=(s&&r);else if(mode==2)inc=(!s&&r);
    return(uint16_t)(s|q+inc);}return(uint16_t)(s|((mode==1&&s)||(mode==2&&!s)));
}
static inline uint32_t lx_f16_f32(uint16_t h) {
  uint32_t s=(uint32_t)(h&0x8000)<<16,e=h>>10&31,m=h&1023;if(e==31)return s|0x7f800000|(m?0x400000|(m<<13):0);
  if(!e){if(!m)return s;int sh=0;while(!(m&1024)){m<<=1;sh++;}m&=1023;return s|((uint32_t)(113-sh)<<23)|(m<<13);}
  return s|((e+112)<<23)|(m<<13);
}
static inline void lx_vec_cvt(Cpu*c,int op,int d,int sr,uint64_t sa,uint32_t sn,uint32_t dn,
                              int truncate,int scalar,int zu){uint8_t a[32],z[32];lx_vec_get(c,sr,sa,sn,a);
  if(scalar)lx_vec_get(c,d,0,dn,z);else memset(z,0,dn);uint32_t count;
  if(op==LX_I32_F64||op==LX_F32_F64)count=sn/4<dn/8?sn/4:dn/8;
  else if(op==LX_F64_I32||op==LX_F64_F32)count=sn/8<dn/4?sn/8:dn/4;
  else count=sn/4<dn/4?sn/4:dn/4;if(scalar)count=1;for(uint32_t i=0;i<count;i++){
    if(op==LX_I32_F32){int32_t x;float y;memcpy(&x,a+i*4,4);y=(float)x;memcpy(z+i*4,&y,4);}
    else if(op==LX_I32_F64){int32_t x;double y;memcpy(&x,a+i*4,4);y=(double)x;memcpy(z+i*8,&y,8);}
    else if(op==LX_F32_I32){float x;int32_t y;memcpy(&x,a+i*4,4);long double q=lx_round_value(c,x,truncate);
      y=!isfinite(q)||q>2147483647.0||q<-2147483648.0?(int32_t)0x80000000u:(int32_t)q;memcpy(z+i*4,&y,4);}
    else if(op==LX_F64_I32){double x;long double q;int32_t y;memcpy(&x,a+i*8,8);q=lx_round_value(c,x,truncate);
      y=!isfinite(q)||q>2147483647.0||q<-2147483648.0?(int32_t)0x80000000u:(int32_t)q;memcpy(z+i*4,&y,4);}
    else if(op==LX_F32_F64){float x;double y;memcpy(&x,a+i*4,4);y=x;memcpy(z+i*8,&y,8);}
    else {double x;float y;memcpy(&x,a+i*8,8);y=(float)x;memcpy(z+i*4,&y,4);}}
  lx_vec_put(c,d,0,dn,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_f16_to_f32(Cpu*c,int d,int sr,uint64_t sa,uint32_t n,int zu){uint8_t a[16],z[32];
  lx_vec_get(c,sr,sa,n/2,a);for(uint32_t i=0;i<n/4;i++){uint16_t h;uint32_t q;memcpy(&h,a+i*2,2);
    q=lx_f16_f32(h);memcpy(z+i*4,&q,4);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_f32_to_f16(Cpu*c,int dr,uint64_t da,int sr,uint64_t sa,uint32_t n,uint32_t mode){uint8_t a[32],z[16];
  if(mode&4)mode=(c->mxcsr>>13)&3;lx_vec_get(c,sr,sa,n,a);for(uint32_t i=0;i<n/4;i++){uint32_t q;uint16_t h;memcpy(&q,a+i*4,4);
    h=lx_f32_f16(q,mode);memcpy(z+i*2,&h,2);}lx_vec_put(c,dr,da,n/2,z);}
static inline void lx_vec_fma(Cpu*c,int kind,int form,int d,int br,uint64_t ba,int cr,uint64_t ca,
                              uint32_t n,uint32_t ew,int scalar){uint8_t a[32],b[32],v[32],z[32];
  lx_vec_get(c,d,0,n,a);lx_vec_get(c,br,ba,n,b);lx_vec_get(c,cr,ca,n,v);memcpy(z,a,n);
  for(uint32_t i=0;i<(scalar?1:n/ew);i++){if(ew==4){float x,y,w,p,q,t,r;memcpy(&x,a+i*4,4);memcpy(&y,b+i*4,4);
    memcpy(&w,v+i*4,4);p=form==132?x:form==213?x:y;q=form==132?w:form==213?y:w;t=form==132?y:form==213?w:x;
    if(kind&1)p=-p;if(kind&2)t=-t;r=fmaf(p,q,t);memcpy(z+i*4,&r,4);}else{double x,y,w,p,q,t,r;
    memcpy(&x,a+i*8,8);memcpy(&y,b+i*8,8);memcpy(&w,v+i*8,8);p=form==132?x:form==213?x:y;
    q=form==132?w:form==213?y:w;t=form==132?y:form==213?w:x;if(kind&1)p=-p;if(kind&2)t=-t;
    r=fma(p,q,t);memcpy(z+i*8,&r,8);}}
  lx_vec_put(c,d,0,n,z);if(n==16)lx_vec_zero_upper(c,d);}
"#;
