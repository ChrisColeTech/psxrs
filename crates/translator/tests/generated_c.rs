use std::path::Path;
use std::process::Command;

use psxrs_translator::{
    EmitOptions, decode_function_in_image, emit_chunks, emit_function_table, runtime_header,
};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[test]
fn full_generated_c_fixture() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/l1-generated");
    std::fs::create_dir_all(&output).unwrap();
    let functions = fixture().unwrap();
    let chunks = emit_chunks(&functions, &EmitOptions::default()).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), &chunks[0].c).unwrap();
    std::fs::write(output.join("table.c"), emit_function_table(&functions)).unwrap();
    std::fs::write(output.join("harness.c"), harness()).unwrap();
    std::fs::write(output.join("oracle.s"), oracle()).unwrap();
    let executable = output.join("fixture.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args([
            "-std=c11",
            "-O2",
            "chunk.c",
            "table.c",
            "harness.c",
            "oracle.s",
            "-o",
        ])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&executable).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("fixture=byte-identical"), "{stdout}");
    assert!(stdout.contains("generated_c_over_native="), "{stdout}");
    print!("{stdout}");
}

fn fixture() -> Result<Vec<psxrs_translator::DecodedFunction>, psxrs_translator::TranslateError> {
    let mut image = vec![0u8; 0x200];
    let main = [
        0xb8, 1, 0, 0, 0, 0x83, 0xf8, 2, 0x75, 5, 0xb8, 99, 0, 0, 0, 0x50, 0x5b, 0xe8, 10, 0, 0, 0,
        0xb8, 0, 0, 0, 0, 0xe8, 32, 0, 0, 0,
    ];
    image[..main.len()].copy_from_slice(&main);
    image[0x20..0x24].copy_from_slice(&[0x83, 0xc0, 5, 0xc3]);
    image[0x40..0x4e].copy_from_slice(&[
        0x83, 0xf8, 1, 0x77, 7, 0xff, 0x24, 0xc5, 0x00, 0x11, 0, 0, 0xc3, 0xc3,
    ]);
    image[0x100..0x108].copy_from_slice(&0x104cu64.to_le_bytes());
    image[0x108..0x110].copy_from_slice(&0x104du64.to_le_bytes());
    image[0x80..0x89].copy_from_slice(&[0x48, 0x01, 0xd8, 0x48, 0x11, 0xc8, 0x48, 0x31, 0xc2]);
    [
        ("main", 0x1000, 0x1020),
        ("callee", 0x1020, 0x1024),
        ("table", 0x1040, 0x104e),
        ("oracle", 0x1080, 0x1089),
    ]
    .into_iter()
    .map(|(name, start, end)| decode_function_in_image(name, &image, 0x1000, start, end))
    .collect()
}

fn harness() -> &'static str {
    r#"#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>
void f_1000(Cpu *c);
void f_1080(Cpu *c);
void native_case(Cpu *c);
static double run(int lifted) {
  LARGE_INTEGER hz,a,b; QueryPerformanceFrequency(&hz); QueryPerformanceCounter(&a);
  Cpu c={0}; c.rflags=2;
  for(unsigned i=0;i<2000000;i++) { c.gpr[0]+=i; c.gpr[1]=i*17+3; c.gpr[3]=i+9;
    if(lifted) f_1080(&c); else native_case(&c); }
  QueryPerformanceCounter(&b); return (double)(b.QuadPart-a.QuadPart)*1e9/hz.QuadPart/6000000.0;
}
int main(void) {
  uint8_t memory[0x2000]={0}; Cpu c={0};
  c.memory_base=(uint64_t)(uintptr_t)memory; c.memory_size=sizeof(memory);
  c.stack_base=0; c.stack_size=0x100; c.gpr[4]=0x80; c.rflags=2;
  uint64_t a=0x104c,b=0x104d; memcpy(memory+0x1100,&a,8); memcpy(memory+0x1108,&b,8);
  f_1000(&c);
  Cpu expected={0}; expected.gpr[0]=0; expected.gpr[3]=1; expected.gpr[4]=0x80;
  expected.rip=0x1020; expected.rflags=c.rflags; expected.memory_base=c.memory_base;
  expected.memory_size=sizeof(memory); expected.stack_base=0; expected.stack_size=0x100;
  uint64_t return_slot=0; memcpy(&return_slot,memory+0x78,8);
  if(memcmp(&c,&expected,sizeof(c))||return_slot!=0x1020) return 1;
  uint64_t vectors[][4]={{0,0,0,2},{~0ull,1,7,3},{0x7fffffffffffffffull,1,9,2},
    {0x8000000000000000ull,~0ull,11,3}};
  for(unsigned i=0;i<4;i++){Cpu n={0},l={0};n.rflags=l.rflags=vectors[i][3];
    n.gpr[0]=l.gpr[0]=vectors[i][0];n.gpr[3]=l.gpr[3]=vectors[i][1];
    n.gpr[1]=l.gpr[1]=vectors[i][2];n.gpr[2]=l.gpr[2]=0x55aa;
    native_case(&n);f_1080(&l);
    if(memcmp(n.gpr,l.gpr,sizeof(n.gpr))||((n.rflags^l.rflags)&0x8c5)) return 2;}
  double native[5],lifted[5];for(int i=0;i<6;i++){double n=run(0),l=run(1);
    if(i){native[i-1]=n;lifted[i-1]=l;}}
  for(int i=0;i<5;i++)for(int j=i+1;j<5;j++){if(native[j]<native[i]){double q=native[i];native[i]=native[j];native[j]=q;}
    if(lifted[j]<lifted[i]){double q=lifted[i];lifted[i]=lifted[j];lifted[j]=q;}}
  puts("fixture=byte-identical");printf("native_ns_per_instruction=%.3f\n",native[2]);
  printf("generated_c_ns_per_instruction=%.3f\n",lifted[2]);
  printf("generated_c_over_native=%.3f\n",lifted[2]/native[2]);return 0;
}
"#
}

fn oracle() -> &'static str {
    r#".text
.intel_syntax noprefix
.globl native_case
native_case:
  push rbx
  mov r9, rcx
  push qword ptr [r9+136]
  popfq
  mov rax, [r9]
  mov rbx, [r9+24]
  mov rcx, [r9+8]
  mov rdx, [r9+16]
  add rax, rbx
  adc rax, rcx
  xor rdx, rax
  mov [r9], rax
  mov [r9+16], rdx
  pushfq
  pop rax
  mov [r9+136], rax
  pop rbx
  ret
"#
}
