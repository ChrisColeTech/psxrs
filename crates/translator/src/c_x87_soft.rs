/// The portable x87 value path (docs/13 §2.2 item 3): the arm64 `#else` of `c_x87.rs`. It computes
/// on software `lx_f80` values (`c_f80*.rs`) under the guest's control word and flags; `c_x87.rs`
/// keeps the hardware `long double` path for `LX_NATIVE_X86`.
pub const X87_SOFT_HEADER: &str = r#"
#if !defined(LX_NATIVE_X86)
enum { LX_XADD,LX_XMUL,LX_XSUB,LX_XSUBR,LX_XDIV,LX_XDIVR };
static inline uint16_t lx_x87_control(uint64_t v){return(uint16_t)((v&0x1f3f)|0x40);}
#define lx_x87_real lx_f80
#define LX_X87_ONE ((lx_f80){0x8000000000000000ull,0x3fff})
#define LX_X87_ZERO ((lx_f80){0,0})
#define LX_X87_CONSTANT(NAME,SIG,SE) ((lx_f80){SIG,SE})
static inline int lx_x87_rc(const Cpu*c){return(c->x87.control>>10)&3;}
static inline uint32_t lx_x87_top(Cpu*c){return(c->x87.status>>11)&7;}
static inline uint32_t lx_x87_slot(Cpu*c,uint32_t i){return(lx_x87_top(c)+i)&7;}
static inline lx_f80 lx_x87_get(Cpu*c,uint32_t i){lx_f80 z;memcpy(&z.sig,&c->x87.registers[lx_x87_slot(c,i)],8);
  memcpy(&z.se,(uint8_t*)&c->x87.registers[lx_x87_slot(c,i)]+8,2);return z;}
static inline void lx_x87_tag(Cpu*c,uint32_t s,uint32_t tag){
  c->x87.tag=(uint16_t)((c->x87.tag&~(3u<<(s*2)))|((tag&3)<<(s*2)));}
static inline void lx_x87_set(Cpu*c,uint32_t i,lx_f80 v){uint32_t s=lx_x87_slot(c,i);
  memcpy(&c->x87.registers[s],&v.sig,8);memcpy((uint8_t*)&c->x87.registers[s]+8,&v.se,2);
  lx_x87_tag(c,s,lx_f80_is_zero(v)?1:(lx_f80_is_nan(v)||lx_f80_is_inf(v)?2:0));}
static inline void lx_x87_push(Cpu*c,lx_f80 v){uint32_t t=(lx_x87_top(c)-1)&7;
  c->x87.status=(uint16_t)((c->x87.status&~0x3800)|(t<<11));lx_x87_set(c,0,v);}
static inline void lx_x87_pop(Cpu*c){uint32_t t=lx_x87_top(c);lx_x87_tag(c,t,3);t=(t+1)&7;
  c->x87.status=(uint16_t)((c->x87.status&~0x3800)|(t<<11));}
static inline lx_f80 lx_x87_value(const uint8_t*q,uint32_t n,int integer){
  if(!integer){if(n==4){uint32_t v;memcpy(&v,q,4);return lx_f80_from_ieee(v,32);}
    if(n==8){uint64_t v;memcpy(&v,q,8);return lx_f80_from_ieee(v,64);}
    lx_f80 z;memcpy(&z.sig,q,8);memcpy(&z.se,q+8,2);return z;}
  if(n==2){int16_t v;memcpy(&v,q,2);return lx_f80_from_u64(v<0,(uint64_t)(v<0?-(int64_t)v:v));}
  if(n==4){int32_t v;memcpy(&v,q,4);return lx_f80_from_u64(v<0,(uint64_t)(v<0?-(int64_t)v:v));}
  int64_t v;memcpy(&v,q,8);return lx_f80_from_u64(v<0,v<0?(uint64_t)(-(v+1))+1:(uint64_t)v);}
static inline lx_f80 lx_x87_load(Cpu*c,uint64_t a,uint32_t n,int integer){uint8_t q[10]={0};
  if(!lx_range(c,a,n))return LX_X87_ZERO;lx_guest_read(LX_RESOLVED(c),q,n);return lx_x87_value(q,n,integer);}
static inline lx_f80 lx_x87_operand(Cpu*c,uint64_t a,uint32_t n,int integer){return lx_x87_load(c,a,n,integer);}
static inline void lx_x87_store(Cpu*c,uint64_t a,uint32_t n,int integer,int truncate,int pop){
  lx_f80 v=lx_x87_get(c,0);int rc=lx_x87_rc(c);uint16_t st=0;
  if(integer){uint64_t x=lx_f80_to_int(v,rc,truncate,n*8,&st);c->x87.status|=st&0x3d;lx_store(c,a,n,x);}
  else if(n<=8){uint64_t q=lx_f80_to_ieee(v,rc,&st,n==4?32:64);c->x87.status|=st&0x3d;lx_store(c,a,n,q);}
  else if(lx_range_write(c,a,10)){uint8_t q[10];memcpy(q,&v.sig,8);memcpy(q+8,&v.se,2);lx_guest_write(LX_RESOLVED(c),q,10);}
  if(pop)lx_x87_pop(c);}
static inline lx_f80 lx_x87_calc(Cpu*c,int op,lx_f80 left,lx_f80 right){int rc=lx_x87_rc(c);uint16_t st=0;lx_f80 r;
  switch(op){case LX_XADD:r=lx_f80_add(left,right,rc,&st);break;case LX_XMUL:r=lx_f80_mul(left,right,rc,&st);break;
    case LX_XSUB:r=lx_f80_sub(left,right,rc,&st);break;case LX_XSUBR:r=lx_f80_sub(right,left,rc,&st);break;
    case LX_XDIV:r=lx_f80_div(left,right,rc,&st);break;default:r=lx_f80_div(right,left,rc,&st);break;}
  c->x87.status|=st&0x3d;return r;}
static inline void lx_x87_arith(Cpu*c,int op,uint32_t d,uint32_t s,int pop){
  lx_x87_set(c,d,lx_x87_calc(c,op,lx_x87_get(c,d),lx_x87_get(c,s)));if(pop)lx_x87_pop(c);}
static inline void lx_x87_compare(Cpu*c,lx_f80 a,lx_f80 b,int flags,int pop){
  int cmp=lx_f80_compare(a,b),u=cmp==2;int z=u||cmp==0,p=u,carry=u||cmp<0;
  if(flags){c->rflags=(c->rflags&~0x8d5ull)|(z?0x40:0)|(p?4:0)|(carry?1:0);}
  else{c->x87.status=(uint16_t)((c->x87.status&~0x4500)|(z?0x4000:0)|(p?0x400:0)|(carry?0x100:0));}
  if(pop)lx_x87_pop(c);}
static inline lx_f80 lx_x87_neg(lx_f80 x){return lx_f80_neg(x);}
static inline lx_f80 lx_x87_abs(lx_f80 x){return lx_f80_abs(x);}
static inline lx_f80 lx_x87_roundint(Cpu*c,lx_f80 x){uint16_t st=0;lx_f80 r=lx_f80_round_int(x,lx_x87_rc(c),&st);
  c->x87.status|=st&0x3d;return r;}
static inline void lx_emms(Cpu*c){c->x87.tag=0xffff;c->x87.mmx_active=0;}
static inline void lx_x87_env_put(Cpu*c,uint8_t*q){
  for(uint32_t s=0;s<8;s++)if((c->x87.tag>>(s*2)&3)!=3){X87Register*r=&c->x87.registers[s];uint32_t e=r->exponent_sign&0x7fff;
    lx_x87_tag(c,s,!e&&!r->significand?1:!e||e==0x7fff||!(r->significand>>63)?2:0);}
  memset(q,0,28);memset(q+2,0xff,2);memset(q+6,0xff,2);memset(q+10,0xff,2);memset(q+26,0xff,2);
  memcpy(q,&c->x87.control,2);memcpy(q+4,&c->x87.status,2);memcpy(q+8,&c->x87.tag,2);}
static inline void lx_x87_env_get(Cpu*c,const uint8_t*q){memcpy(&c->x87.control,q,2);
  c->x87.control=lx_x87_control(c->x87.control);memcpy(&c->x87.status,q+4,2);memcpy(&c->x87.tag,q+8,2);}
static inline void lx_x87_env(Cpu*c,uint64_t a,int load){if(!(load?lx_range(c,a,28):lx_range_write(c,a,28)))return;uint8_t q[28];uint64_t p=LX_RESOLVED(c);
  if(load){lx_guest_read(p,q,28);lx_x87_env_get(c,q);}else{lx_x87_env_put(c,q);lx_guest_write(p,q,28);}}
static inline void lx_x87_stack(Cpu*c,uint8_t*q,uint32_t step,int load){for(uint32_t i=0;i<8;i++){
  X87Register*r=&c->x87.registers[lx_x87_slot(c,i)];if(load)memcpy(r,q+i*step,10);else memcpy(q+i*step,r,10);}}
static inline void lx_x87_state(Cpu*c,uint64_t a,int load){if(!(load?lx_range(c,a,108):lx_range_write(c,a,108)))return;uint8_t q[108];uint64_t p=LX_RESOLVED(c);
  if(load){lx_guest_read(p,q,108);lx_x87_env_get(c,q);lx_x87_stack(c,q+28,10,1);}
  else{lx_x87_env_put(c,q);lx_x87_stack(c,q+28,10,0);lx_guest_write(p,q,108);c->x87.control=0x37f;c->x87.status=0;c->x87.tag=0xffff;}}
static inline void lx_fxstate(Cpu*c,uint64_t a,int load){uint8_t q[512]={0};if(!(load?lx_range(c,a,512):lx_range_write(c,a,512)))return;
  if(load){lx_guest_read(LX_RESOLVED(c),q,512);memcpy(&c->x87.control,q,2);memcpy(&c->x87.status,q+2,2);
    uint8_t abr=q[4];c->x87.tag=0;for(int i=0;i<8;i++)if(!(abr&(1u<<i)))c->x87.tag|=(uint16_t)(3u<<(i*2));
    memcpy(&c->mxcsr,q+24,4);lx_mxcsr_load(c);lx_x87_stack(c,q+32,16,1);for(int i=0;i<16;i++)memcpy(c->ymm[i].bytes,q+160+i*16,16);}
  else{memcpy(q,&c->x87.control,2);memcpy(q+2,&c->x87.status,2);for(int i=0;i<8;i++)if(((c->x87.tag>>(i*2))&3)!=3)q[4]|=1u<<i;
    lx_mxcsr_fold(c);memcpy(q+24,&c->mxcsr,4);uint32_t mask=0xffff;memcpy(q+28,&mask,4);lx_x87_stack(c,q+32,16,0);
    for(int i=0;i<16;i++)memcpy(q+160+i*16,c->ymm[i].bytes,16);lx_guest_write(LX_RESOLVED(c),q,416);}}
#endif
"#;
