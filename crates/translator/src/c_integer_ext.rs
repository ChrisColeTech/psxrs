pub const INTEGER_EXT_HEADER: &str = r#"
enum { LX_IEQ,LX_IGT,LX_IMIN,LX_IMAX,LX_IMULLO,LX_IABS };
static inline int64_t lx_sign_extend(uint64_t x,uint32_t bits){return(int64_t)(x<<(64-bits))>>(64-bits);}
static inline void lx_vec_integer_ext(Cpu*c,int op,int sign,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                      uint32_t n,uint32_t ew,int zu){uint8_t a[32],b[32],z[32];
  lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n;i+=ew){uint64_t x=0,y=0,r=0,m=ew==8?UINT64_MAX:((1ull<<(ew*8))-1);
    memcpy(&x,a+i,ew);memcpy(&y,b+i,ew);if(op==LX_IEQ)r=x==y?m:0;
    else if(op==LX_IGT)r=lx_sign_extend(x,ew*8)>lx_sign_extend(y,ew*8)?m:0;
    else if(op==LX_IMIN)r=sign?(lx_sign_extend(x,ew*8)<lx_sign_extend(y,ew*8)?x:y):(x<y?x:y);
    else if(op==LX_IMAX)r=sign?(lx_sign_extend(x,ew*8)>lx_sign_extend(y,ew*8)?x:y):(x>y?x:y);
    else if(op==LX_IMULLO)r=(x*y)&m;else{int64_t q=lx_sign_extend(x,ew*8);r=(uint64_t)(q<0?-q:q)&m;}
    memcpy(z+i,&r,ew);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_broadcast(Cpu*c,int d,int sr,uint64_t sa,uint32_t n,uint32_t ew,int zu){
  uint8_t a[8],z[32];lx_vec_get(c,sr,sa,ew,a);for(uint32_t i=0;i<n;i+=ew)memcpy(z+i,a,ew);
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_lane(Cpu*c,int insert,int dr,uint64_t da,int sr,uint64_t sa,uint32_t lane,int integer){
  (void)integer;if(insert){uint8_t z[32],q[16];lx_vec_get(c,dr,da,32,z);lx_vec_get(c,sr,sa,16,q);
    memcpy(z+(lane&1)*16,q,16);lx_vec_put(c,dr,da,32,z);}else{uint8_t q[32];lx_vec_get(c,sr,sa,32,q);
    lx_vec_put(c,dr,da,16,q+(lane&1)*16);}}
static inline void lx_vec_permute(Cpu*c,int d,int ar,uint64_t aa,int cr,uint64_t ca,uint32_t n,
                                  uint32_t ew,uint32_t imm,int control_vector,int zu){uint8_t a[32],v[32],z[32];
  lx_vec_get(c,ar,aa,n,a);if(control_vector)lx_vec_get(c,cr,ca,n,v);uint32_t lanes=n/ew;
  for(uint32_t i=0;i<lanes;i++){uint32_t k;if(control_vector){memcpy(&k,v+i*ew,4);k&=lanes-1;}
    else{k=(imm>>(i*2))&3;if(n==32&&ew==8)k&=3;else k=(i&~3u)|k;}memcpy(z+i*ew,a+k*ew,ew);}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline uint32_t lx_vec_movemask(Cpu*c,int sr,uint64_t sa,uint32_t n,uint32_t ew){uint8_t a[32];
  lx_vec_get(c,sr,sa,n,a);uint32_t r=0;for(uint32_t i=0;i<n/ew;i++)r|=(uint32_t)(a[(i+1)*ew-1]>>7)<<i;return r;}
"#;
