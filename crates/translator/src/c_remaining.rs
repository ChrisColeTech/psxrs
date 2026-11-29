pub const REMAINING_HEADER: &str = r#"
static inline void lx_vec_addsub(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,int zu){uint8_t a[32],b[32],z[32];
 lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n/4;i++){float x,y,q;memcpy(&x,a+i*4,4);memcpy(&y,b+i*4,4);
 q=i&1?x+y:x-y;memcpy(z+i*4,&q,4);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_perm2(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t imm){uint8_t a[32],b[32],z[32];
 lx_vec_get(c,ar,aa,32,a);lx_vec_get(c,br,ba,32,b);for(int h=0;h<2;h++){uint32_t q=imm>>(h*4);
 if(q&8)memset(z+h*16,0,16);else memcpy(z+h*16,(q&2?b:a)+(q&1)*16,16);}lx_vec_put(c,d,0,32,z);}
static inline void lx_vec_addus_b(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,int zu){uint8_t a[32],b[32],z[32];
 lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n;i++){uint32_t q=a[i]+b[i];z[i]=(uint8_t)(q>255?255:q);}
 lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_phminposuw(Cpu*c,int d,int sr,uint64_t sa,int zu){uint16_t a[8],z[8]={0};lx_vec_get(c,sr,sa,16,(uint8_t*)a);
 z[0]=a[0];for(uint16_t i=1;i<8;i++)if(a[i]<z[0])z[0]=a[i],z[1]=i;lx_vec_put(c,d,0,16,(uint8_t*)z);if(zu)lx_vec_zero_upper(c,d);}
static inline uint32_t lx_pcmpstr(Cpu*c,int ar,uint64_t aa,int br,uint64_t ba,int la,int lb,uint32_t imm,int mask){
 uint8_t a[16],b[16],out[16]={0};lx_vec_get(c,ar,aa,16,a);lx_vec_get(c,br,ba,16,b);int ew=(imm&1)?2:1,max=16/ew;
 if(la==INT_MIN){la=0;while(la<max&&lx_lane_read(a,la*ew,ew))la++;}else{if(la<0)la=-la;if(la>max)la=max;}
 if(lb==INT_MIN){lb=0;while(lb<max&&lx_lane_read(b,lb*ew,ew))lb++;}else{if(lb<0)lb=-lb;if(lb>max)lb=max;}
 uint32_t r=0,kind=(imm>>2)&3;for(int j=0;j<max;j++){int hit=0;if(kind==0){for(int i=0;i<la;i++)hit|=j<lb&&lx_lane_read(a,i*ew,ew)==lx_lane_read(b,j*ew,ew);}
  else if(kind==1){for(int i=0;i+1<la;i+=2){int64_t x=lx_lane_read(b,j*ew,ew),lo=lx_lane_read(a,i*ew,ew),hi=lx_lane_read(a,(i+1)*ew,ew);
   if(imm&2)x=lx_sign_extend(x,ew*8),lo=lx_sign_extend(lo,ew*8),hi=lx_sign_extend(hi,ew*8);hit|=j<lb&&x>=lo&&x<=hi;}}
  else if(kind==2)hit=(j>=la&&j>=lb)||(j<la&&j<lb&&lx_lane_read(a,j*ew,ew)==lx_lane_read(b,j*ew,ew));
  else{hit=1;for(int i=0;i<la;i++)if(j+i>=lb||lx_lane_read(a,i*ew,ew)!=lx_lane_read(b,(j+i)*ew,ew)){hit=0;break;}}
  if(hit)r|=1u<<j;}uint32_t all=(1u<<max)-1,valid=lb==max?all:(1u<<lb)-1;if(imm&0x10)r=~r;
 if((imm&0x30)==0x30)r=(r&valid)|(~valid&all);r&=all;c->rflags=(c->rflags&~0x8d5ull)|(r?1:0)|(r&1?0x800:0)|(la<max?0x80:0)|(lb<max?0x40:0);
 if(mask){if(imm&0x40){for(int i=0;i<max;i++)if(r&(1u<<i))memset(out+i*ew,0xff,ew);}else memcpy(out,&r,ew);lx_vec_put(c,0,0,16,out);return 0;}
 if(!r)return max;return imm&0x40?31-__builtin_clz(r):(uint32_t)__builtin_ctz(r);}
"#;
