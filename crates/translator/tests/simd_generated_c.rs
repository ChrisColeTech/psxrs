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
    let chunks = emit_chunks(&[legacy, vex], &EmitOptions::default()).unwrap();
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
void f_2000(Cpu *c); void f_2010(Cpu *c); void native_addps(Cpu *c);
static uint32_t next(uint32_t *q){*q=*q*1664525u+1013904223u;return *q;}
int main(void){uint32_t seed=7;for(unsigned k=0;k<20000;k++){Cpu n={0},l={0};
  n.mxcsr=l.mxcsr=0x1f80;for(unsigned i=0;i<32;i++){uint8_t q=(uint8_t)next(&seed);
    n.ymm[0].bytes[i]=l.ymm[0].bytes[i]=q;q=(uint8_t)next(&seed);
    n.ymm[1].bytes[i]=l.ymm[1].bytes[i]=q;}
  native_addps(&n);f_2000(&l);if(memcmp(n.ymm[0].bytes,l.ymm[0].bytes,32))return 1;
  Cpu v={0};v.mxcsr=0x1f80;memcpy(v.ymm[2].bytes,n.ymm[0].bytes,32);
  memset(v.ymm[0].bytes,0xaa,32);f_2010(&v);
  if(memcmp(v.ymm[0].bytes,n.ymm[0].bytes,16))return 2;
  for(unsigned i=16;i<32;i++)if(v.ymm[0].bytes[i])return 3;}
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
"#
}
