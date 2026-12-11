/* Compare packed execution against independent scalar lanes, including sticky flags. */
static const uint32_t cases[] = {
  0,0x80000000,1,0x80000001,0x007fffff,0x00800000,0x00800001,
  0x3f800000,0xbf800000,0x3f800001,0x3eaaaaab,0x7f7fffff,0xff7fffff,
  0x7f800000,0xff800000,0x7fc00000,0xffc01234,0x7f800001,0xff800001
};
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
  }
  return 0;
}
