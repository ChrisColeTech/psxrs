pub const REMAINING_HEADER: &str = r#"
static inline void lx_vec_addsub(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t ew,int zu){uint8_t a[32],b[32],z[32];
 lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n/ew;i++){if(ew==4){float x,y,q;memcpy(&x,a+i*4,4);memcpy(&y,b+i*4,4);
 q=i&1?x+y:x-y;memcpy(z+i*4,&q,4);}else{double x,y,q;memcpy(&x,a+i*8,8);memcpy(&y,b+i*8,8);q=i&1?x+y:x-y;memcpy(z+i*8,&q,8);}}
 lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
/* PADDSB/PADDSW/PSUBSB/PSUBSW: signed lanes of ew bytes, the sum or difference saturated. */
static inline void lx_vec_adds(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t ew,int sub,int zu){uint8_t a[32],b[32],z[32];
 lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);int32_t hi=ew==1?127:32767,lo=-hi-1;for(uint32_t i=0;i<n;i+=ew){
  int32_t x=(int32_t)lx_sign_extend(lx_lane_read(a,i,ew),ew*8),y=(int32_t)lx_sign_extend(lx_lane_read(b,i,ew),ew*8),q=sub?x-y:x+y;
  q=q>hi?hi:q<lo?lo:q;memcpy(z+i,&q,ew);}
 lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_perm2(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t imm){uint8_t a[32],b[32],z[32];
 lx_vec_get(c,ar,aa,32,a);lx_vec_get(c,br,ba,32,b);for(int h=0;h<2;h++){uint32_t q=imm>>(h*4);
 if(q&8)memset(z+h*16,0,16);else memcpy(z+h*16,(q&2?b:a)+(q&1)*16,16);}lx_vec_put(c,d,0,32,z);}
/* PADDUSB/PADDUSW/PSUBUSB/PSUBUSW: unsigned lanes of ew bytes, the sum or difference saturated. */
static inline void lx_vec_addus(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t ew,int sub,int zu){uint8_t a[32],b[32],z[32];
 lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t i=0;i<n;i+=ew){
  uint32_t x=(uint32_t)lx_lane_read(a,i,ew),y=(uint32_t)lx_lane_read(b,i,ew),m=ew==1?255:65535,q=sub?(x>y?x-y:0):x+y;
  q=q>m?m:q;memcpy(z+i,&q,ew);}
 lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
static inline void lx_vec_dot(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t ew,uint32_t imm,int zu){uint8_t a[32],b[32],z[32]={0};
 lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);uint32_t lanes=16/ew;for(uint32_t h=0;h<n/16;h++){float pf[4]={0},sf=0;double pd[2]={0},sd=0;
  for(uint32_t j=0;j<lanes;j++)if(imm&(1u<<(j+4))){if(ew==4){float x,y;memcpy(&x,a+h*16+j*ew,ew);memcpy(&y,b+h*16+j*ew,ew);volatile float p=x*y;pf[j]=p;}
   else{double x,y;memcpy(&x,a+h*16+j*ew,ew);memcpy(&y,b+h*16+j*ew,ew);volatile double p=x*y;pd[j]=p;}}
  if(ew==4){volatile float l=pf[0]+pf[1],r=pf[2]+pf[3];sf=l+r;}else sd=pd[0]+pd[1];
  for(uint32_t j=0;j<lanes;j++)if(imm&(1u<<j)){if(ew==4)memcpy(z+h*16+j*ew,&sf,ew);else memcpy(z+h*16+j*ew,&sd,ew);}}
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
  /* A match that runs past the register's end counts; one that runs past the string's does not. */
  else{hit=1;for(int i=0;i<la&&j+i<max;i++)if(j+i>=lb||lx_lane_read(a,i*ew,ew)!=lx_lane_read(b,(j+i)*ew,ew)){hit=0;break;}}
  if(hit)r|=1u<<j;}uint32_t all=(1u<<max)-1,valid=lb==max?all:(1u<<lb)-1;
 /* The masked negation leaves the elements past the second string's end alone. */
 if(imm&0x10)r^=imm&0x20?valid:all;c->rflags=(c->rflags&~0x8d5ull)|(r?1:0)|(r&1?0x800:0)|(la<max?0x80:0)|(lb<max?0x40:0);
 if(mask){if(imm&0x40){for(int i=0;i<max;i++)if(r&(1u<<i))memset(out+i*ew,0xff,ew);}else memcpy(out,&r,2);lx_vec_put(c,0,0,16,out);return 0;}
 if(!r)return max;return imm&0x40?31-__builtin_clz(r):(uint32_t)__builtin_ctz(r);}
/* The counter, its processor id and the cpuid table the x86 builtins give the low-level code. On
   another host the runner defines them (as it defines `lx_host_import`): docs/13 §2.2 item 1. */
#if defined(LX_NATIVE_X86)
static inline uint64_t lx_tsc(void){return __rdtsc();}
static inline uint64_t lx_tsc_aux(void){unsigned k;__builtin_ia32_rdtscp(&k);return k;}
static inline void lx_cpuid(uint32_t leaf,uint32_t subleaf,uint32_t out[4]){
 __cpuid_count(leaf,subleaf,&out[0],&out[1],&out[2],&out[3]);}
#else
uint64_t lx_tsc(void);
uint64_t lx_tsc_aux(void);
void lx_cpuid(uint32_t leaf,uint32_t subleaf,uint32_t out[4]);
#endif
#if defined(LX_NATIVE_X86)
static inline uint64_t lx_segment_selector(int n){uint16_t s=0;switch(n){
 case 0:__asm__ volatile("mov %%es,%0":"=r"(s));break;case 1:__asm__ volatile("mov %%cs,%0":"=r"(s));break;
 case 2:__asm__ volatile("mov %%ss,%0":"=r"(s));break;default:__asm__ volatile("mov %%ds,%0":"=r"(s));break;}return s;}
#else
/* No segment registers: the flat user selectors the x86 lift reads from its own process (CS 0x33,
   DS/ES/SS 0x2b). reference-matched; the console's own values are unmeasured (Q-M7). */
static inline uint64_t lx_segment_selector(int n){return n==1?0x33:0x2b;}
#endif
"#;
