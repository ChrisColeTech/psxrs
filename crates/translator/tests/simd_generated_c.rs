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
    let chunks = emit_chunks(
        &[legacy, vex, wide, scalar, x87, mxcsr],
        &EmitOptions::default(),
    )
    .unwrap();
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
void f_2000(Cpu*);void f_2010(Cpu*);void f_2020(Cpu*);void f_2030(Cpu*);void f_2040(Cpu*);void f_2050(Cpu*);
void native_addps(Cpu *c);void native_addps256(Cpu *c);
static uint32_t next(uint32_t *q){*q=*q*1664525u+1013904223u;return *q;}
int main(void){uint32_t seed=7;for(unsigned k=0;k<20000;k++){Cpu n={0},l={0};
  n.mxcsr=l.mxcsr=0x1f80;for(unsigned i=0;i<32;i++){uint8_t q=(uint8_t)next(&seed);
    n.ymm[0].bytes[i]=l.ymm[0].bytes[i]=q;q=(uint8_t)next(&seed);
    n.ymm[1].bytes[i]=l.ymm[1].bytes[i]=q;}
  native_addps(&n);f_2000(&l);if(memcmp(n.ymm[0].bytes,l.ymm[0].bytes,32))return 1;
  Cpu v={0};v.mxcsr=0x1f80;memcpy(v.ymm[2].bytes,n.ymm[0].bytes,32);
  memset(v.ymm[0].bytes,0xaa,32);f_2010(&v);
  if(memcmp(v.ymm[0].bytes,n.ymm[0].bytes,16))return 2;
  for(unsigned i=16;i<32;i++)if(v.ymm[0].bytes[i])return 3;
  for(unsigned j=0;j<8;j++){float a=(float)j+0.25f,b=(float)j-0.5f;memcpy(l.ymm[1].bytes+j*4,&a,4);memcpy(l.ymm[2].bytes+j*4,&b,4);}
  Cpu w=l;w.ymm[0]=l.ymm[1];w.ymm[1]=l.ymm[2];native_addps256(&w);
  memset(l.ymm[0].bytes,0,32);f_2020(&l);if(memcmp(w.ymm[0].bytes,l.ymm[0].bytes,32))return 4;
  Cpu s=n;s.ymm[0]=n.ymm[0];f_2030(&s);if(memcmp(s.ymm[0].bytes+4,n.ymm[0].bytes+4,12))return 5;}
  Cpu x={0};x.x87.tag=0xffff;f_2040(&x);if(lx_x87_get(&x,0)!=1.0L)return 6;
  uint32_t m=0x9fc0;Cpu z={0};z.memory_base=(uint64_t)(uintptr_t)&m;z.memory_size=4;f_2050(&z);if(z.mxcsr!=m)return 7;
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
  ret
.globl native_addps256
native_addps256:
  vmovups ymm0, [rcx+192]
  vaddps ymm0, ymm0, [rcx+224]
  vmovups [rcx+192], ymm0
  vzeroupper
  ret
"#
}
