use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[test]
fn generated_simd_matches_native_destination_bytes() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/l2-generated");
    std::fs::create_dir_all(&output).unwrap();
    let legacy = decode_function("addps", &[0x0f, 0x58, 0xc1], 0x2000, 0x2003).unwrap();
    let vex = decode_function("vaddps", &[0xc5, 0xf0, 0x58, 0xc2], 0x2010, 0x2014).unwrap();
    let wide = decode_function("vaddps256", &[0xc5, 0xf4, 0x58, 0xc2], 0x2020, 0x2024).unwrap();
    let scalar = decode_function("addss", &[0xf3, 0x0f, 0x58, 0xc1], 0x2030, 0x2034).unwrap();
    let x87 = decode_function("fld1", &[0xd9, 0xe8], 0x2040, 0x2042).unwrap();
    let mxcsr = decode_function("ldmxcsr", &[0x0f, 0xae, 0x10], 0x2050, 0x2053).unwrap();
    let fma = decode_function(
        "vfmadd213ps",
        &[0xc4, 0xe2, 0x75, 0xa8, 0xc2],
        0x2060,
        0x2065,
    )
    .unwrap();
    let chunks = emit_chunks(
        &[legacy, vex, wide, scalar, x87, mxcsr, fma],
        &EmitOptions::default(),
    )
    .unwrap();
    assert!(!chunks[0].c.contains("lx_vec_fp"));
    assert!(chunks[0].c.contains("LX_PS(add,LX_VADD,c,"));
    assert!(chunks[0].c.contains("lx_add_ps256"));
    assert!(chunks[0].c.contains("lx_fmadd213_ps256"));
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), &chunks[0].c).unwrap();
    std::fs::write(output.join("harness.c"), harness()).unwrap();
    std::fs::write(output.join("oracle.s"), oracle()).unwrap();
    let executable = output.join("fixture.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args(["-std=c11", "-O2", "chunk.c", "harness.c", "oracle.s", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let assembly_compile = Command::new(CLANG)
        .current_dir(&output)
        .args(["-std=c11", "-O2", "-S", "chunk.c", "-o", "chunk.s"])
        .output()
        .unwrap();
    assert!(
        assembly_compile.status.success(),
        "{}",
        String::from_utf8_lossy(&assembly_compile.stderr)
    );
    let assembly = std::fs::read_to_string(output.join("chunk.s")).unwrap();
    assert!(assembly.contains("addss"));
    assert!(assembly.matches("addps").count() >= 3);
    assert!(assembly.contains("vfmadd213ps"));
    let fma_body = assembly
        .split("f_2060:")
        .nth(1)
        .unwrap()
        .split(".seh_endproc")
        .next()
        .unwrap();
    // The only call is the dispatch at the end.
    let calls = fma_body.lines().filter(|line| line.contains("callq"));
    let calls: Vec<_> = calls.filter(|line| !line.contains("lx_dispatch")).collect();
    assert!(calls.is_empty(), "FMA helper did not inline: {calls:?}");
    // The guest's `ldmxcsr` loads the hardware; an ordinary SIMD function leaves MXCSR alone,
    // since the runner keeps the guest's loaded (LIFT-SPEED item 3).
    assert!(assembly.contains("ldmxcsr"));
    let addps = assembly.split("f_2000:").nth(1).unwrap();
    let addps = addps.split(".seh_endproc").next().unwrap();
    assert!(
        !addps.contains("ldmxcsr") && !addps.contains("stmxcsr"),
        "{addps}"
    );
    for forbidden in ["fegetround", "fesetround", "feclearexcept", "fetestexcept"] {
        assert!(
            !assembly.contains(forbidden),
            "generated hot path calls {forbidden}"
        );
    }
    let run = Command::new(executable).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "simd=byte-identical\r\n"
    );
}

fn harness() -> &'static str {
    r#"#include "psxrs_cpu.h"
#include <stdio.h>
#include <stdlib.h>
void f_2000(Cpu*);void f_2010(Cpu*);void f_2020(Cpu*);void f_2030(Cpu*);void f_2040(Cpu*);void f_2050(Cpu*);void f_2060(Cpu*);
void native_addps(Cpu *c);void native_addps256(Cpu *c);void native_fmadd(Cpu *c);
/* A case has no `ret`: it is done when it reaches its end. */
void lx_dispatch(Cpu *c){switch(c->rip){case 0x2003:case 0x2014:case 0x2024:case 0x2034:case 0x2042:
  case 0x2053:case 0x2065:return;default:printf("left for %llx\n",(unsigned long long)c->rip);exit(10);}}
static uint32_t next(uint32_t *q){*q=*q*1664525u+1013904223u;return *q;}
int main(void){uint32_t seed=7;for(unsigned k=0;k<20000;k++){Cpu n={0},l={0};
  n.mxcsr=l.mxcsr=0x1f80;for(unsigned i=0;i<32;i++){uint8_t q=(uint8_t)next(&seed);
    n.ymm[0].bytes[i]=l.ymm[0].bytes[i]=q;q=(uint8_t)next(&seed);
    n.ymm[1].bytes[i]=l.ymm[1].bytes[i]=q;}
  _mm_setcsr(n.mxcsr);native_addps(&n);lx_guest_call(&l,f_2000);if(memcmp(n.ymm[0].bytes,l.ymm[0].bytes,32)||((n.mxcsr^l.mxcsr)&0x3f))return 1;
  Cpu v={0};v.mxcsr=0x1f80;memcpy(v.ymm[2].bytes,n.ymm[0].bytes,32);
  memset(v.ymm[0].bytes,0xaa,32);lx_guest_call(&v,f_2010);
  if(memcmp(v.ymm[0].bytes,n.ymm[0].bytes,16))return 2;
  for(unsigned i=16;i<32;i++)if(v.ymm[0].bytes[i])return 3;
  for(unsigned j=0;j<8;j++){float a=(float)j+0.25f,b=(float)j-0.5f;memcpy(l.ymm[1].bytes+j*4,&a,4);memcpy(l.ymm[2].bytes+j*4,&b,4);}
  Cpu w=l;w.ymm[0]=l.ymm[1];w.ymm[1]=l.ymm[2];native_addps256(&w);
  memset(l.ymm[0].bytes,0,32);lx_guest_call(&l,f_2020);if(memcmp(w.ymm[0].bytes,l.ymm[0].bytes,32))return 4;
  Cpu s=n;s.ymm[0]=n.ymm[0];lx_guest_call(&s,f_2030);if(memcmp(s.ymm[0].bytes+4,n.ymm[0].bytes+4,12))return 5;}
  uint32_t controls[]={0x1f80,0x3f80,0x5f80,0x7f80,0x1fc0};for(unsigned k=0;k<5;k++){Cpu n={0},l={0};
    n.mxcsr=l.mxcsr=controls[k];uint32_t a=k==4?1:0x3f800000u,b=k==4?0:0x33800000u;
    for(int j=0;j<4;j++)memcpy(n.ymm[0].bytes+j*4,&a,4),memcpy(l.ymm[0].bytes+j*4,&a,4),
      memcpy(n.ymm[1].bytes+j*4,&b,4),memcpy(l.ymm[1].bytes+j*4,&b,4);
    _mm_setcsr(n.mxcsr);native_addps(&n);lx_guest_call(&l,f_2000);if(memcmp(n.ymm[0].bytes,l.ymm[0].bytes,16)||
      ((n.mxcsr^l.mxcsr)&0x603f))return 8;}
  Cpu x={0};x.x87.tag=0xffff;lx_guest_call(&x,f_2040);if(lx_x87_get(&x,0)!=1.0L)return 6;
  uint32_t m=0x9fc0;Cpu z={0};z.memory_base=(uint64_t)(uintptr_t)&m;z.memory_size=4;lx_guest_call(&z,f_2050);if(z.mxcsr!=m)return 7;
  Cpu fn={0},fl={0};fn.mxcsr=fl.mxcsr=0x1f80;for(int i=0;i<8;i++){float a=i+.5f,b=i+1.25f,d=i-2.0f;
    memcpy(fn.ymm[0].bytes+i*4,&d,4);memcpy(fl.ymm[0].bytes+i*4,&d,4);memcpy(fn.ymm[1].bytes+i*4,&a,4);
    memcpy(fl.ymm[1].bytes+i*4,&a,4);memcpy(fn.ymm[2].bytes+i*4,&b,4);memcpy(fl.ymm[2].bytes+i*4,&b,4);}
  _mm_setcsr(fn.mxcsr);native_fmadd(&fn);lx_guest_call(&fl,f_2060);if(memcmp(fn.ymm[0].bytes,fl.ymm[0].bytes,32))return 9;
  puts("simd=byte-identical");return 0;}
"#
}

fn oracle() -> &'static str {
    r#".text
.intel_syntax noprefix
.globl native_addps
native_addps:
  movups xmm0, [rcx+192]
  addps xmm0, [rcx+224]
  movups [rcx+192], xmm0
  stmxcsr [rcx+704]
  ret
.globl native_addps256
native_addps256:
  vmovups ymm0, [rcx+192]
  vaddps ymm0, ymm0, [rcx+224]
  vmovups [rcx+192], ymm0
  stmxcsr [rcx+704]
  vzeroupper
  ret
.globl native_fmadd
native_fmadd:
  vmovups ymm0, [rcx+192]
  vmovups ymm1, [rcx+224]
  vmovups ymm2, [rcx+256]
  vfmadd213ps ymm0, ymm1, ymm2
  vmovups [rcx+192], ymm0
  stmxcsr [rcx+704]
  vzeroupper
  ret
"#
}
