pub const LANE_EXT_HEADER: &str = r#"
enum { LX_PACK_SS,LX_PACK_US,LX_WIDEN,LX_SIGN,LX_AVG,LX_MADD,LX_MUL_EVEN };
static inline void lx_vec_pack(Cpu*c,int unsign,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,
                               uint32_t inew,uint32_t outew,int zu){uint8_t a[32],b[32],z[32];
  lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t base=0;base<n;base+=16){uint32_t count=16/inew;
    for(uint32_t j=0;j<count*2;j++){const uint8_t*s=j<count?a:b;uint32_t k=j%count;
      int64_t v=lx_sign_extend(lx_lane_read(s,base+k*inew,inew),inew*8);uint64_t q;
      if(unsign)q=(uint64_t)lx_clamp_i64(v,0,(1ll<<(outew*8))-1);else q=(uint64_t)lx_clamp_i64(v,-(1ll<<(outew*8-1)),(1ll<<(outew*8-1))-1);
      memcpy(z+base+j*outew,&q,outew);}}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_widen(Cpu*c,int sign,int d,int sr,uint64_t sa,uint32_t n,uint32_t inew,uint32_t outew,int zu){
  uint8_t a[32],z[32];uint32_t count=n/outew;lx_vec_get(c,sr,sa,count*inew,a);for(uint32_t i=0;i<count;i++){
    uint64_t q=lx_lane_read(a,i*inew,inew);if(sign)q=(uint64_t)lx_sign_extend(q,inew*8);memcpy(z+i*outew,&q,outew);}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_sign(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t ew,int zu){
  uint8_t a[32],b[32],z[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n;i+=ew){
    int64_t x=lx_sign_extend(lx_lane_read(a,i,ew),ew*8),s=lx_sign_extend(lx_lane_read(b,i,ew),ew*8);
    uint64_t q=s<0?(uint64_t)-x:s?x:0;memcpy(z+i,&q,ew);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_avg(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t ew,int zu){
  uint8_t a[32],b[32],z[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n;i+=ew){
    uint64_t q=(lx_lane_read(a,i,ew)+lx_lane_read(b,i,ew)+1)>>1;memcpy(z+i,&q,ew);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_align(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t imm,int zu){
  uint8_t a[32],b[32],z[32],q[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t base=0;base<n;base+=16){
    memcpy(q,b+base,16);memcpy(q+16,a+base,16);memset(z+base,0,16);
    if(imm<32)memcpy(z+base,q+imm,imm<=16?16:32-imm);}lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_insert(Cpu*c,int d,int sr,uint64_t sa,uint64_t value,uint32_t ew,uint32_t lane,int zu){
  uint8_t z[32];lx_vec_get(c,sr,sa,32,z);memcpy(z+(lane%(16/ew))*ew,&value,ew);lx_vec_put(c,d,0,32,z);if(zu)lx_vec_zero_upper(c,d);}
static inline uint64_t lx_vec_extract(Cpu*c,int sr,uint64_t sa,uint32_t ew,uint32_t lane){uint8_t a[32];
  lx_vec_get(c,sr,sa,16,a);return lx_lane_read(a,(lane%(16/ew))*ew,ew);}
static inline void lx_insertps(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t imm,int zu){
  uint8_t a[16],b[16],z[16];lx_vec_get(c,ar,aa,16,a);lx_vec_get(c,br,ba,br<0?4:16,b);memcpy(z,a,16);
  memcpy(z+((imm>>4)&3)*4,b+(br<0?0:((imm>>6)&3)*4),4);for(uint32_t i=0;i<4;i++)if(imm&(1u<<i))memset(z+i*4,0,4);
  lx_vec_put(c,d,0,16,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_dup(Cpu*c,int op,int d,int sr,uint64_t sa,uint32_t n,int zu){uint8_t a[32],z[32];
  lx_vec_get(c,sr,sa,op==0&&n==16?8:n,a);for(uint32_t base=0;base<n;base+=16){if(op==0){memcpy(z+base,a+base,8);memcpy(z+base+8,a+base,8);}
    else for(uint32_t i=0;i<4;i++)memcpy(z+base+i*4,a+base+((i&2)+(op==1))*4,4);}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_partial(Cpu*c,int op,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t ew,int zu){
  uint8_t a[16],b[16],z[16];lx_vec_get(c,ar,aa,16,a);lx_vec_get(c,br,ba,op==3?16:ew,b);memcpy(z,a,16);
  if(op==0)memcpy(z,b,ew);else if(op==1||op==2)memcpy(z+16-ew,b,ew);else memcpy(z,b+16-ew,ew);
  lx_vec_put(c,d,0,16,z);if(zu)lx_vec_zero_upper(c,d);}
/* Only the selected lanes are accessed: another thread may own the others, or they may not exist.
   On x86 that is the instruction itself, 16 bytes at a time, unless the operand passes the end of
   guest memory. */
static inline void lx_vec_mask_move(Cpu*c,int store,int dr,uint64_t da,int mr,uint64_t ma,int sr,uint64_t sa,
                                    uint32_t n,uint32_t ew,int zu){uint8_t m[32],z[32]={0};
  lx_vec_get(c,mr,ma,n,m);
#if defined(LX_NATIVE_X86)
#define LX_MASK_LOAD(OP) __asm__ volatile(OP " %2,%1,%0":"=x"(q):"x"(k),"m"(*p):"memory")
#define LX_MASK_STORE(OP) __asm__ volatile(OP " %1,%2,%0":"+m"(*p):"x"(q),"x"(k):"memory")
  uint64_t at=store?da:sa;if(at<=LX_MEMORY_SIZE(c)&&n<=LX_MEMORY_SIZE(c)-at){
    for(uint32_t i=0;i<n;i+=16){__m128 k,q;__m128_u*p=(__m128_u*)(uintptr_t)(LX_MEMORY_BASE(c)+at+i);
      memcpy(&k,m+i,16);if(store){memcpy(&q,c->ymm[sr].bytes+i,16);
        if(ew==4)LX_MASK_STORE("vmaskmovps");else LX_MASK_STORE("vmaskmovpd");}
      else{if(ew==4)LX_MASK_LOAD("vmaskmovps");else LX_MASK_LOAD("vmaskmovpd");memcpy(z+i,&q,16);}}
    if(!store){lx_vec_put(c,dr,0,n,z);if(zu)lx_vec_zero_upper(c,dr);}return;}
#undef LX_MASK_LOAD
#undef LX_MASK_STORE
#endif
  for(uint32_t i=0;i<n;i+=ew)if(m[i+ew-1]&0x80){
    if(sr<0)lx_vec_get(c,sr,sa+i,ew,z+i);else memcpy(z+i,c->ymm[sr].bytes+i,ew);
    if(store)lx_vec_put(c,dr,da+i,ew,z+i);}
  if(!store){lx_vec_put(c,dr,0,n,z);if(zu)lx_vec_zero_upper(c,dr);}}
"#;
