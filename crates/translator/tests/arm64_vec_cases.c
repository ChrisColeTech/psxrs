/* Operands: zeros, denormals, normals near the edges, infinities and NaNs. */
static const uint32_t cases[] = {
  0,0x80000000,1,0x80000001,0x007fffff,0x00800000,0x00800001,
  0x3f800000,0xbf800000,0x3f800001,0x3eaaaaab,0x7f7fffff,0xff7fffff,
  0x7f800000,0xff800000,0x7fc00000,0xffc01234,0x7f800001,0xff800001,
  0x00ffffff,0x80800000,0x7e800000,0x3f7fffff,0x40490fdb
};
/* The scalar lane as `lx_fp32` computes it, under the guest's mode: the reference for the
   scalar fast path (`lx_normal_ss`), with every upper lane `a`'s. */
static void slow_ss(Cpu*c,int op,const uint8_t*a,const uint8_t*b,uint8_t*z) {
  memcpy(z,a,16);float x,y,r;memcpy(&x,a,4);memcpy(&y,b,4);
  int round=lx_round_mode(c->mxcsr);if(round!=FE_TONEAREST)fesetround(round);
  r=lx_fp32(c,op,x,y);if(round!=FE_TONEAREST)fesetround(FE_TONEAREST);memcpy(z,&r,4);
}
static int check_scalar(void) {
  static Cpu fast,slow;
  const unsigned count=sizeof(cases)/sizeof(cases[0]);
  for(unsigned mode=0;mode<16;++mode)
  for(unsigned op=0;op<=LX_VMAX;++op)
  for(unsigned a=0;a<count;++a)
  for(unsigned b=0;b<count;++b) {
    uint32_t mxcsr=0x1f80|((mode&3)<<13)|((mode&4)?64:0)|((mode&8)?0x8000:0);
    uint8_t x[16],y[16],z[16];
    for(unsigned lane=0;lane<4;++lane) {
      uint32_t p=cases[(a+lane*5)%count],q=cases[(b+lane*7)%count];
      memcpy(x+lane*4,&p,4);memcpy(y+lane*4,&q,4);
    }
    slow.mxcsr=mxcsr;lx_mxcsr_load(&slow);slow_ss(&slow,op,x,y,z);lx_mxcsr_fold(&slow);
    memcpy(fast.ymm[1].bytes,x,16);memcpy(fast.ymm[2].bytes,y,16);
    fast.mxcsr=mxcsr;lx_mxcsr_load(&fast);
    lx_vec_fp(&fast,op,0,1,0,2,0,16,4,1,0);lx_mxcsr_fold(&fast);
    if(memcmp(z,fast.ymm[0].bytes,16)||fast.mxcsr!=slow.mxcsr) {
      printf("scalar mode=%u op=%u a=%u b=%u flags=%x/%x\n",mode,op,a,b,fast.mxcsr,slow.mxcsr);
      return 10;
    }
    if(op>LX_VDIV)continue;
    /* The call site's form (`LX_SS`), into another register with its upper half zeroed. */
    memset(fast.ymm[3].bytes,0x5a,32);fast.mxcsr=mxcsr;lx_mxcsr_load(&fast);
    if(op==LX_VADD)LX_SS(add,LX_VADD,(&fast),3,1,0,2,0,1);
    else if(op==LX_VSUB)LX_SS(sub,LX_VSUB,(&fast),3,1,0,2,0,1);
    else if(op==LX_VMUL)LX_SS(mul,LX_VMUL,(&fast),3,1,0,2,0,1);
    else LX_SS(div,LX_VDIV,(&fast),3,1,0,2,0,1);
    lx_mxcsr_fold(&fast);
    static const uint8_t zeros[16];
    if(memcmp(z,fast.ymm[3].bytes,16)||memcmp(zeros,fast.ymm[3].bytes+16,16)||
       fast.mxcsr!=slow.mxcsr) {
      printf("call site mode=%u op=%u a=%u b=%u flags=%x/%x\n",mode,op,a,b,fast.mxcsr,
        slow.mxcsr);
      return 11;
    }
  }
  return 0;
}
/* Compare packed execution against independent scalar lanes, including sticky flags. */
static int check_packed(void) {
  static Cpu packed,scalar;
  const unsigned count=sizeof(cases)/sizeof(cases[0]);
  for(unsigned n=16;n<=32;n+=16)
  for(unsigned mode=0;mode<16;++mode)
  for(unsigned op=0;op<=LX_VDIV;++op)
  for(unsigned a=0;a<count;++a)
  for(unsigned b=0;b<count;++b) {
    uint32_t expected[8];
    uint32_t mxcsr=0x1f80|((mode&3)<<13)|((mode&4)?64:0)|((mode&8)?0x8000:0);
    for(unsigned lane=0;lane<n/4;++lane) {
      uint32_t x=cases[(a+lane)%count],y=cases[(b+lane)%count];
      memcpy(packed.ymm[1].bytes+lane*4,&x,4);
      memcpy(packed.ymm[2].bytes+lane*4,&y,4);
    }
    scalar.mxcsr=mxcsr;lx_mxcsr_load(&scalar);
    for(unsigned lane=0;lane<n/4;++lane) {
      memcpy(scalar.ymm[1].bytes,packed.ymm[1].bytes+lane*4,4);
      memcpy(scalar.ymm[2].bytes,packed.ymm[2].bytes+lane*4,4);
      lx_vec_fp(&scalar,op,0,1,0,2,0,16,4,1,0);
      memcpy(&expected[lane],scalar.ymm[0].bytes,4);
    }
    lx_mxcsr_fold(&scalar);
    packed.mxcsr=mxcsr;lx_mxcsr_load(&packed);
    lx_vec_fp(&packed,op,0,1,0,2,0,n,4,0,0);lx_mxcsr_fold(&packed);
    if(memcmp(expected,packed.ymm[0].bytes,n)||packed.mxcsr!=scalar.mxcsr) {
      printf("packed n=%u mode=%u op=%u a=%u b=%u flags=%x/%x\n",
        n,mode,op,a,b,packed.mxcsr,scalar.mxcsr);
      return 9;
    }
    if(n!=16)continue;
    /* The call site's form (`LX_PS`): a register operand, then the same bytes in memory. */
    static uint8_t memory[64];static const uint8_t zeros[16];
    packed.memory_base=(uint64_t)(uintptr_t)memory;packed.memory_size=sizeof memory;
    memcpy(memory+20,packed.ymm[2].bytes,16);
    for(int at=0;at<2;++at) {
      memset(packed.ymm[3].bytes,0x5a,32);packed.mxcsr=mxcsr;lx_mxcsr_load(&packed);
      int br=at?-1:2;uint64_t ba=at?20:0;
      if(op==LX_VADD)LX_PS(add,LX_VADD,(&packed),3,1,0,br,ba,1);
      else if(op==LX_VSUB)LX_PS(sub,LX_VSUB,(&packed),3,1,0,br,ba,1);
      else if(op==LX_VMUL)LX_PS(mul,LX_VMUL,(&packed),3,1,0,br,ba,1);
      else LX_PS(div,LX_VDIV,(&packed),3,1,0,br,ba,1);
      lx_mxcsr_fold(&packed);
      if(memcmp(expected,packed.ymm[3].bytes,16)||memcmp(zeros,packed.ymm[3].bytes+16,16)||
         packed.mxcsr!=scalar.mxcsr) {
        printf("packed site %d mode=%u op=%u a=%u b=%u flags=%x/%x\n",at,mode,op,a,b,
          packed.mxcsr,scalar.mxcsr);
        return 12;
      }
    }
  }
  return 0;
}
