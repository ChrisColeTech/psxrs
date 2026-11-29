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
  long double v=lx_x87_get(c,0);if(integer){int old=fegetround();if(truncate)fesetround(FE_TOWARDZERO);
    long double q=nearbyintl(v);if(n==2){int16_t x=(q>32767||q<-32768||isnan(q))?INT16_MIN:(int16_t)q;lx_store(c,a,2,(uint16_t)x);}
    else if(n==4){int32_t x=(q>2147483647.L||q<-2147483648.L||isnan(q))?INT32_MIN:(int32_t)q;lx_store(c,a,4,(uint32_t)x);}
    else{int64_t x=(q>9223372036854775807.L||q<-9223372036854775808.L||isnan(q))?INT64_MIN:(int64_t)q;lx_store(c,a,8,(uint64_t)x);}fesetround(old);
  }else if(n==4){float x=(float)v;uint32_t q;memcpy(&q,&x,4);lx_store(c,a,4,q);}
  else if(n==8){double x=(double)v;uint64_t q;memcpy(&q,&x,8);lx_store(c,a,8,q);}
  else if(lx_range(c,a,10))memcpy((void*)(uintptr_t)(c->memory_base+a),&v,10);if(pop)lx_x87_pop(c);}
static inline long double lx_x87_op(int op,long double a,long double b){switch(op){case LX_XADD:return a+b;
  case LX_XMUL:return a*b;case LX_XSUB:return a-b;case LX_XSUBR:return b-a;case LX_XDIV:return a/b;
  default:return b/a;}}
static inline void lx_x87_arith(Cpu*c,int op,uint32_t d,uint32_t s,int pop){
  lx_x87_set(c,d,lx_x87_op(op,lx_x87_get(c,d),lx_x87_get(c,s)));if(pop)lx_x87_pop(c);}
static inline void lx_x87_compare(Cpu*c,long double a,long double b,int flags,int pop){int u=isnan(a)||isnan(b);
  int z=!u&&a==b,p=u,carry=u||a<b;if(flags){c->rflags=(c->rflags&~0x45ull)|(z?0x40:0)|(p?4:0)|(carry?1:0);}
  else{c->x87.status=(uint16_t)((c->x87.status&~0x4500)|(z?0x4000:0)|(p?0x400:0)|(carry?0x100:0));}
  if(pop)lx_x87_pop(c);}
static inline void lx_emms(Cpu*c){c->x87.tag=0xffff;c->x87.mmx_active=0;}
"#;
