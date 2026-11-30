pub const X87_HEADER: &str = r#"
enum { LX_XADD,LX_XMUL,LX_XSUB,LX_XSUBR,LX_XDIV,LX_XDIVR };
static inline uint32_t lx_x87_top(Cpu*c){return(c->x87.status>>11)&7;}
static inline uint32_t lx_x87_slot(Cpu*c,uint32_t i){return(lx_x87_top(c)+i)&7;}
static inline long double lx_x87_get(Cpu*c,uint32_t i){long double v=0;
  memcpy(&v,&c->x87.registers[lx_x87_slot(c,i)],10);return v;}
static inline void lx_x87_tag(Cpu*c,uint32_t s,uint32_t tag){
  c->x87.tag=(uint16_t)((c->x87.tag&~(3u<<(s*2)))|((tag&3)<<(s*2)));}
static inline void lx_x87_set(Cpu*c,uint32_t i,long double v){uint32_t s=lx_x87_slot(c,i);
  memset(&c->x87.registers[s],0,sizeof(X87Register));memcpy(&c->x87.registers[s],&v,10);
  lx_x87_tag(c,s,v==0?1:(isfinite(v)?0:2));}
static inline void lx_x87_push(Cpu*c,long double v){uint32_t top=(lx_x87_top(c)-1)&7;
  c->x87.status=(uint16_t)((c->x87.status&~0x3800)|(top<<11));lx_x87_set(c,0,v);}
static inline void lx_x87_pop(Cpu*c){uint32_t top=lx_x87_top(c);lx_x87_tag(c,top,3);top=(top+1)&7;
  c->x87.status=(uint16_t)((c->x87.status&~0x3800)|(top<<11));}
static inline long double lx_x87_load(Cpu*c,uint64_t a,uint32_t n,int integer){uint8_t q[10]={0};
  if(!lx_range(c,a,n))return 0;memcpy(q,(void*)(uintptr_t)(c->memory_base+a),n);if(!integer){
    if(n==4){float v;memcpy(&v,q,4);return v;}if(n==8){double v;memcpy(&v,q,8);return v;}
    long double v=0;memcpy(&v,q,10);return v;}if(n==2){int16_t v;memcpy(&v,q,2);return v;}
  if(n==4){int32_t v;memcpy(&v,q,4);return v;}int64_t v;memcpy(&v,q,8);return(long double)v;}
static inline void lx_x87_store(Cpu*c,uint64_t a,uint32_t n,int integer,int truncate,int pop){
  long double v=lx_x87_get(c,0);if(integer){long double q;if(truncate)q=truncl(v);else switch((c->x87.control>>10)&3){
    case 1:q=floorl(v);break;case 2:q=ceill(v);break;case 3:q=truncl(v);break;default:q=nearbyintl(v);}
    if(n==2){int16_t x=(q>32767||q<-32768||isnan(q))?INT16_MIN:(int16_t)q;lx_store(c,a,2,(uint16_t)x);}
    else if(n==4){int32_t x=(q>2147483647.L||q<-2147483648.L||isnan(q))?INT32_MIN:(int32_t)q;lx_store(c,a,4,(uint32_t)x);}
    else{int64_t x=(q>9223372036854775807.L||q<-9223372036854775808.L||isnan(q))?INT64_MIN:(int64_t)q;lx_store(c,a,8,(uint64_t)x);}
  }else if(n==4){float x=(float)v;uint32_t q;memcpy(&q,&x,4);lx_store(c,a,4,q);}
  else if(n==8){double x=(double)v;uint64_t q;memcpy(&q,&x,8);lx_store(c,a,8,q);}
  else if(lx_range(c,a,10))memcpy((void*)(uintptr_t)(c->memory_base+a),&v,10);if(pop)lx_x87_pop(c);}
static inline long double lx_x87_op(int op,long double a,long double b){switch(op){case LX_XADD:return a+b;
  case LX_XMUL:return a*b;case LX_XSUB:return a-b;case LX_XSUBR:return b-a;case LX_XDIV:return a/b;
  default:return b/a;}}
static inline long double lx_x87_calc(Cpu*c,int op,long double a,long double b){int old=fegetround();int mode=(c->x87.control>>10)&3;
  fesetround(mode==1?FE_DOWNWARD:mode==2?FE_UPWARD:mode==3?FE_TOWARDZERO:FE_TONEAREST);feclearexcept(FE_ALL_EXCEPT);
  long double q=lx_x87_op(op,a,b);int e=fetestexcept(FE_ALL_EXCEPT);if(e&FE_INVALID)c->x87.status|=1;
  if(e&FE_DIVBYZERO)c->x87.status|=4;if(e&FE_OVERFLOW)c->x87.status|=8;if(e&FE_UNDERFLOW)c->x87.status|=16;
  if(e&FE_INEXACT)c->x87.status|=32;fesetround(old);return q;}
static inline void lx_x87_arith(Cpu*c,int op,uint32_t d,uint32_t s,int pop){
  lx_x87_set(c,d,lx_x87_calc(c,op,lx_x87_get(c,d),lx_x87_get(c,s)));if(pop)lx_x87_pop(c);}
static inline void lx_x87_compare(Cpu*c,long double a,long double b,int flags,int pop){int u=isnan(a)||isnan(b);
  int z=!u&&a==b,p=u,carry=u||a<b;if(flags){c->rflags=(c->rflags&~0x45ull)|(z?0x40:0)|(p?4:0)|(carry?1:0);}
  else{c->x87.status=(uint16_t)((c->x87.status&~0x4500)|(z?0x4000:0)|(p?0x400:0)|(carry?0x100:0));}
  if(pop)lx_x87_pop(c);}
static inline void lx_emms(Cpu*c){c->x87.tag=0xffff;c->x87.mmx_active=0;}
static inline void lx_x87_env(Cpu*c,uint64_t a,int load){uint8_t q[28]={0};if(!lx_range(c,a,28))return;
 if(load){memcpy(q,(void*)(uintptr_t)(c->memory_base+a),28);memcpy(&c->x87.control,q,2);memcpy(&c->x87.status,q+4,2);
  memcpy(&c->x87.tag,q+8,2);}else{memcpy(q,&c->x87.control,2);memcpy(q+4,&c->x87.status,2);memcpy(q+8,&c->x87.tag,2);
  memcpy((void*)(uintptr_t)(c->memory_base+a),q,28);}}
static inline void lx_x87_state(Cpu*c,uint64_t a,int load){uint8_t q[108]={0};if(!lx_range(c,a,108))return;
 if(load){memcpy(q,(void*)(uintptr_t)(c->memory_base+a),108);memcpy(&c->x87.control,q,2);
  memcpy(&c->x87.status,q+4,2);memcpy(&c->x87.tag,q+8,2);for(int i=0;i<8;i++)memcpy(&c->x87.registers[i],q+28+i*10,10);}
 else{memcpy(q,&c->x87.control,2);memcpy(q+4,&c->x87.status,2);memcpy(q+8,&c->x87.tag,2);
  for(int i=0;i<8;i++)memcpy(q+28+i*10,&c->x87.registers[i],10);
  memcpy((void*)(uintptr_t)(c->memory_base+a),q,108);c->x87.status=0;c->x87.tag=0xffff;}}
static inline void lx_fxstate(Cpu*c,uint64_t a,int load){uint8_t q[512]={0};if(!lx_range(c,a,512))return;
  if(load){memcpy(q,(void*)(uintptr_t)(c->memory_base+a),512);memcpy(&c->x87.control,q,2);memcpy(&c->x87.status,q+2,2);
    uint8_t abr=q[4];c->x87.tag=0;for(int i=0;i<8;i++)if(!(abr&(1u<<i)))c->x87.tag|=(uint16_t)(3u<<(i*2));
    memcpy(&c->mxcsr,q+24,4);memcpy(c->x87.registers,q+32,128);for(int i=0;i<16;i++)memcpy(c->ymm[i].bytes,q+160+i*16,16);}
  else{memcpy(q,&c->x87.control,2);memcpy(q+2,&c->x87.status,2);for(int i=0;i<8;i++)if(((c->x87.tag>>(i*2))&3)!=3)q[4]|=1u<<i;
    memcpy(q+24,&c->mxcsr,4);uint32_t mask=0xffff;memcpy(q+28,&mask,4);memcpy(q+32,c->x87.registers,128);
    for(int i=0;i<16;i++)memcpy(q+160+i*16,c->ymm[i].bytes,16);memcpy((void*)(uintptr_t)(c->memory_base+a),q,512);}}
"#;
