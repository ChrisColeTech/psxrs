use std::path::Path;
use std::process::Command;

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[test]
fn edge_and_random_family_oracle() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/l2-families");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), translator::runtime_header()).unwrap();
    std::fs::write(output.join("oracle.c"), fixture()).unwrap();
    let executable = output.join("oracle.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args([
            "-std=c11", "-O2", "-mavx2", "-mf16c", "-mfma", "oracle.c", "-o",
        ])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(executable).output().unwrap();
    assert!(
        run.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("families=edge+random-identical"),
        "{stdout}"
    );
}

fn fixture() -> &'static str {
    r#"#include "psxrs_cpu.h"
#include <immintrin.h>
#include <stdio.h>
static uint32_t rnd(uint32_t*q){*q=*q*1664525u+1013904223u;return *q;}
static int eq(const void*a,const void*b,size_t n){return memcmp(a,b,n)==0;}
int main(void){Cpu c={0};c.mxcsr=0x1f80;uint32_t seed=9;
  const uint32_t edge[]={0,0x80000000u,0x7f800000u,0xff800000u,0x7fc12345u,1,0x80000001u};
  for(unsigned k=0;k<10000;k++){for(unsigned i=0;i<8;i++){uint32_t a=k<7?edge[k]:rnd(&seed),b=rnd(&seed);
    memcpy(c.ymm[1].bytes+i*4,&a,4);memcpy(c.ymm[2].bytes+i*4,&b,4);}
    __m128 a=_mm_loadu_ps((float*)c.ymm[1].bytes),b=_mm_loadu_ps((float*)c.ymm[2].bytes);
    __m128 q=_mm_cmp_ps(a,b,_CMP_UNORD_Q);lx_vec_compare(&c,0,1,0,2,0,16,4,0,3,0);
    if(!eq(&q,c.ymm[0].bytes,16))return 1;
    q=_mm_shuffle_ps(a,b,0x1b);lx_vec_shuffle(&c,LX_SHUFPS,0,1,0,2,0,16,4,0x1b,0);
    if(!eq(&q,c.ymm[0].bytes,16))return 2;
    q=_mm_dp_ps(a,b,0xf1);lx_vec_dot(&c,0,1,0,2,0,16,4,0xf1,0);
    if(!eq(&q,c.ymm[0].bytes,16)){float nq,gq;memcpy(&nq,&q,4);memcpy(&gq,c.ymm[0].bytes,4);
      if(!(isnan(nq)&&isnan(gq))){printf("dot mismatch %08x %08x\n",*(uint32_t*)&q,*(uint32_t*)c.ymm[0].bytes);return 19;}}
    __m128i si=_mm_slli_epi32(_mm_castps_si128(a),7);lx_vec_shift(&c,0,0,1,0,16,4,7,0,0);
    if(!eq(&si,c.ymm[0].bytes,16))return 3;
    q=_mm_unpacklo_ps(a,b);lx_vec_shuffle(&c,LX_UNPACK_LO,0,1,0,2,0,16,4,0,0);
    if(!eq(&q,c.ymm[0].bytes,16))return 10;
    q=_mm_blend_ps(a,b,5);lx_vec_blend(&c,0,1,0,2,0,16,4,5,0,0);
    if(!eq(&q,c.ymm[0].bytes,16))return 11;
    __m128i ia=_mm_castps_si128(a),ib=_mm_castps_si128(b),ie=_mm_cmpeq_epi32(ia,ib);
    lx_vec_integer_ext(&c,LX_IEQ,0,0,1,0,2,0,16,4,0);if(!eq(&ie,c.ymm[0].bytes,16))return 12;
    __m128i pk=_mm_packs_epi32(ia,ib);lx_vec_pack(&c,0,0,1,0,2,0,16,4,2,0);
    if(!eq(&pk,c.ymm[0].bytes,16))return 13;
    __m128i wz=_mm_cvtepu8_epi32(ia);lx_vec_widen(&c,0,0,1,0,16,1,4,0);
    if(!eq(&wz,c.ymm[0].bytes,16))return 14;
    int ix=_mm_cmpistri(ia,ib,0x08),gx=lx_pcmpstr(&c,1,0,2,0,INT_MIN,INT_MIN,0x08,0);
    if(ix!=gx)return 17;__m128i sm=_mm_cmpistrm(ia,ib,0x48);lx_pcmpstr(&c,1,0,2,0,INT_MIN,INT_MIN,0x48,1);
    if(!eq(&sm,c.ymm[0].bytes,16))return 18;
    __m128 nrp=_mm_rcp_ps(a);lx_vec_approx(&c,0,0,0,1,0,16,0,0);float*n=(float*)&nrp,*g=(float*)c.ymm[0].bytes;
    for(int j=0;j<4;j++)if(isfinite(n[j])&&isfinite(g[j])&&n[j]!=0&&fabsf((n[j]-g[j])/n[j])>0.001f)return 15;
    __m256 va=_mm256_loadu_ps((float*)c.ymm[1].bytes),vb=_mm256_loadu_ps((float*)c.ymm[2].bytes);
    __m256 vf=_mm256_fmadd_ps(va,vb,va);memcpy(c.ymm[0].bytes,c.ymm[1].bytes,32);
    lx_vec_fma(&c,0,213,0,2,0,1,0,32,4,0);if(!eq(&vf,c.ymm[0].bytes,32))return 4;
    __m128i h=_mm_cvtps_ph(a,0);lx_f32_to_f16(&c,0,0,1,0,16,0);
    if(!eq(&h,c.ymm[0].bytes,8)){uint16_t*x=(uint16_t*)&h,*y=(uint16_t*)c.ymm[0].bytes;
      printf("half mismatch %04x %04x from %08x\n",x[0],y[0],*(uint32_t*)&a);return 5;}
    __m128 hf=_mm_cvtph_ps(h);lx_f16_to_f32(&c,0,0,0,16,0);
    if(!eq(&hf,c.ymm[0].bytes,16))return 6;
    __m128i cv=_mm_cvttps_epi32(a);lx_vec_cvt(&c,LX_F32_I32,0,0,1,0,16,16,1,0,0);
    if(!eq(&cv,c.ymm[0].bytes,16))return 7;}
  lx_x87_push(&c,1.25L);lx_x87_push(&c,-3.5L);long double native=-3.5L+1.25L;
  lx_x87_set(&c,0,lx_x87_op(LX_XADD,lx_x87_get(&c,0),lx_x87_get(&c,1)));
  if(memcmp(&native,&c.x87.registers[lx_x87_top(&c)],10))return 8;
  c.mxcsr=0x1f80;volatile float zero=0,one=1;memcpy(c.ymm[1].bytes,(void*)&one,4);
  memcpy(c.ymm[2].bytes,(void*)&zero,4);_mm_setcsr(0x1f80);__m128 nz=_mm_load_ss((float*)&one);
  __m128 dz=_mm_load_ss((float*)&zero);volatile __m128 nr=_mm_div_ss(nz,dz);(void)nr;
  uint32_t native_mxcsr=_mm_getcsr();lx_vec_fp(&c,LX_VDIV,0,1,0,2,0,16,4,1,0);
  if((native_mxcsr&0x3f)!=(c.mxcsr&0x3f))return 9;
  volatile float roundv=1.75f;memcpy(c.ymm[1].bytes,(void*)&roundv,4);for(uint32_t mode=0;mode<4;mode++){uint32_t mx=0x1f80|(mode<<13);
    _mm_setcsr(mx);int ni;__m128 rv=_mm_load_ss((float*)&roundv);__asm__ volatile("cvtss2si %1,%0":"=r"(ni):"x"(rv));
    c.mxcsr=mx;uint64_t gi=lx_vec_to_int(&c,1,0,4,0,32);
    if((int32_t)gi!=ni){printf("round mismatch %u %d %d\n",mode,ni,(int32_t)gi);return 17;}}
  volatile uint32_t tiny=0x00800000,half=0x3f000000;memcpy(c.ymm[1].bytes,(void*)&tiny,4);memcpy(c.ymm[2].bytes,(void*)&half,4);
  _mm_setcsr(0x9fc0);__m128 ft=_mm_castsi128_ps(_mm_cvtsi32_si128(tiny)),fh=_mm_castsi128_ps(_mm_cvtsi32_si128(half));
  __asm__ volatile("mulss %1,%0":"+x"(ft):"x"(fh));
  c.mxcsr=0x9fc0;lx_vec_fp(&c,LX_VMUL,0,1,0,2,0,16,4,1,0);if(memcmp(&ft,c.ymm[0].bytes,4)){
    printf("ftz mismatch %08x %08x\n",*(uint32_t*)&ft,*(uint32_t*)c.ymm[0].bytes);return 18;}
  c.x87.tag=0;c.x87.mmx_active=1;lx_emms(&c);if(c.x87.tag!=0xffff||c.x87.mmx_active)return 16;
  uint64_t bits=0xfedcba9876543210ull,ex=(bits>>7)&0x1fff;memcpy(c.ymm[0].bytes,&bits,8);lx_extrq(&c,0,13,7);
  uint64_t got;memcpy(&got,c.ymm[0].bytes,8);if(got!=ex)return 17;
  puts("families=edge+random-identical");return 0;}
"#
}
