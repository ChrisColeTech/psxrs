pub const INTEGER_EXT_HEADER: &str = r#"
enum { LX_IEQ,LX_IGT,LX_IMIN,LX_IMAX,LX_IMULLO,LX_IABS };
static inline int64_t lx_sign_extend(uint64_t x,uint32_t bits){return(int64_t)(x<<(64-bits))>>(64-bits);}
static inline uint64_t lx_lane_read(const uint8_t*a,uint32_t at,uint32_t n){uint64_t v=0;memcpy(&v,a+at,n);return v;}
static inline int64_t lx_clamp_i64(int64_t v,int64_t lo,int64_t hi){return v<lo?lo:v>hi?hi:v;}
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
  uint8_t a[16],z[32];lx_vec_get(c,sr,sa,ew,a);for(uint32_t i=0;i<n;i+=ew)memcpy(z+i,a,ew);
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
/* The first source with one half replaced; and one half, which zeroes a register's other half. */
static inline void lx_vec_insert_lane(Cpu*c,int d,int ar,int sr,uint64_t sa,uint32_t lane){uint8_t z[32],q[16];
  lx_vec_get(c,ar,0,32,z);lx_vec_get(c,sr,sa,16,q);memcpy(z+lane*16,q,16);lx_vec_put(c,d,0,32,z);}
static inline void lx_vec_extract_lane(Cpu*c,int dr,uint64_t da,int s,uint32_t lane){uint8_t q[32];
  lx_vec_get(c,s,0,32,q);lx_vec_put(c,dr,da,16,q+lane*16);lx_vec_zero_upper(c,dr);}
static inline void lx_vec_permute(Cpu*c,int d,int ar,uint64_t aa,int cr,uint64_t ca,uint32_t n,
                                  uint32_t ew,uint32_t imm,int control_vector,int zu){uint8_t a[32],v[32],z[32];
  lx_vec_get(c,ar,aa,n,a);if(control_vector)lx_vec_get(c,cr,ca,n,v);uint32_t lanes=n/ew;
  for(uint32_t i=0;i<lanes;i++){uint32_t k;if(control_vector){memcpy(&k,v+i*ew,4);k&=lanes-1;}
    else{k=(imm>>(i*2))&3;if(n==32&&ew==8)k&=3;else k=(i&~3u)|k;}memcpy(z+i*ew,a+k*ew,ew);}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline uint32_t lx_vec_movemask(Cpu*c,int sr,uint64_t sa,uint32_t n,uint32_t ew){uint8_t a[32];
  lx_vec_get(c,sr,sa,n,a);uint32_t r=0;for(uint32_t i=0;i<n/ew;i++)r|=(uint32_t)(a[(i+1)*ew-1]>>7)<<i;return r;}
static inline void lx_vec_variable_shift(Cpu*c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                         uint32_t n,uint32_t ew,int zu){uint8_t a[32],b[32],z[32];
  lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n;i+=ew){uint64_t x=0,q=0,k=0;
    memcpy(&x,a+i,ew);memcpy(&k,b+i,ew);if(k<ew*8){if(op==0)q=x<<k;else if(op==1)q=x>>k;
      else q=(uint64_t)(lx_sign_extend(x,ew*8)>>k);}else if(op==2&&lx_sign_extend(x,ew*8)<0)q=UINT64_MAX;
    memcpy(z+i,&q,ew);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_permute_lane(Cpu*c,int d,int ar,uint64_t aa,int cr,uint64_t ca,uint32_t n,
                                       uint32_t ew,uint32_t imm,int vector,int zu){uint8_t a[32],v[32],z[32];
  lx_vec_get(c,ar,aa,n,a);if(vector)lx_vec_get(c,cr,ca,n,v);for(uint32_t base=0;base<n;base+=16)
    for(uint32_t i=0;i<16/ew;i++){uint32_t k;if(vector){k=(ew==8?v[base+i*ew]>>1:v[base+i*ew])&((16/ew)-1);}
      else k=(ew==8?imm>>(base/8+i):imm>>(i*2))&((16/ew)-1);memcpy(z+base+i*ew,a+base+k*ew,ew);}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_horizontal_int(Cpu*c,int sub,int d,int ar,uint64_t aa,int br,uint64_t ba,
                                         uint32_t n,uint32_t ew,int zu){uint8_t a[32],b[32],z[32];
  lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t base=0;base<n;base+=16){uint32_t half=8/ew;
    for(uint32_t i=0;i<half*2;i++){uint8_t*s=i<half?a:b;uint32_t j=i%half;uint64_t x=lx_lane_read(s,base+j*2*ew,ew);
      uint64_t y=lx_lane_read(s,base+(j*2+1)*ew,ew),q=sub?x-y:x+y;memcpy(z+base+i*ew,&q,ew);}}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
enum { LX_MULDQ,LX_MULUDQ,LX_MULHW,LX_MULHUW,LX_MADDWD,LX_MADDUBSW,LX_SADBW };
static inline void lx_vec_special_int(Cpu*c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,int zu){
  uint8_t a[32],b[32],z[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);memset(z,0,n);
  if(op==LX_MULDQ||op==LX_MULUDQ)for(uint32_t i=0;i<n;i+=8){uint32_t x,y;memcpy(&x,a+i,4);memcpy(&y,b+i,4);
    uint64_t q=op==LX_MULDQ?(uint64_t)((int64_t)(int32_t)x*(int32_t)y):(uint64_t)x*y;memcpy(z+i,&q,8);}
  else if(op==LX_MULHW||op==LX_MULHUW)for(uint32_t i=0;i<n;i+=2){uint16_t x,y,q;memcpy(&x,a+i,2);memcpy(&y,b+i,2);
    q=op==LX_MULHW?(uint16_t)(((int32_t)(int16_t)x*(int16_t)y)>>16):(uint16_t)(((uint32_t)x*y)>>16);memcpy(z+i,&q,2);}
  else if(op==LX_MADDWD)for(uint32_t i=0;i<n;i+=4){int16_t x[2],y[2];int32_t q;memcpy(x,a+i,4);memcpy(y,b+i,4);
    q=(int32_t)x[0]*y[0]+(int32_t)x[1]*y[1];memcpy(z+i,&q,4);}
  else if(op==LX_MADDUBSW)for(uint32_t i=0;i<n;i+=2){int32_t q=a[i]*(int8_t)b[i]+a[i+1]*(int8_t)b[i+1];
    int16_t r=(int16_t)lx_clamp_i64(q,INT16_MIN,INT16_MAX);memcpy(z+i,&r,2);}
  else for(uint32_t base=0;base<n;base+=16)for(uint32_t half=0;half<2;half++){uint64_t q=0;for(uint32_t j=0;j<8;j++)
    q+=a[base+half*8+j]>b[base+half*8+j]?a[base+half*8+j]-b[base+half*8+j]:b[base+half*8+j]-a[base+half*8+j];memcpy(z+base+half*8,&q,8);}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
"#;
