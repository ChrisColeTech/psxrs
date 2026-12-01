use std::path::Path;
use std::process::Command;

use translator::{
    EmitOptions, decode_function_in_image, emit_chunks, emit_function_table, runtime_header,
};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const C_FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];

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
        .arg("-std=c11")
        .args(C_FLAGS)
        .args(["chunk.c", "table.c", "harness.c", "oracle.s", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let chunk_compile = compile_assembly(&output, "chunk.c", "chunk.s").unwrap();
    let harness_compile = compile_assembly(&output, "harness.c", "harness.s").unwrap();
    assert!(
        chunk_compile.status.success(),
        "{}",
        String::from_utf8_lossy(&chunk_compile.stderr)
    );
    assert!(
        harness_compile.status.success(),
        "{}",
        String::from_utf8_lossy(&harness_compile.stderr)
    );
    let chunk_assembly = std::fs::read_to_string(output.join("chunk.s")).unwrap();
    let harness_assembly = std::fs::read_to_string(output.join("harness.s")).unwrap();
    assert!(
        chunk_assembly.contains("f_1080"),
        "generated corpus missing"
    );
    let integer_body = chunk_assembly
        .split("f_1080:")
        .nth(1)
        .unwrap()
        .split(".seh_endproc")
        .next()
        .unwrap();
    assert!(
        !integer_body.contains("stmxcsr") && !integer_body.contains("ldmxcsr"),
        "integer-only function carries MXCSR boundary work"
    );
    assert!(
        harness_assembly.contains("native_case"),
        "native corpus missing"
    );
    assert!(harness_assembly.contains("f_1080"), "lifted corpus missing");
    assert!(
        harness_assembly.matches("call").count() >= 4,
        "timed calls missing"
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
    assert!(stdout.contains("checksums=equal"), "{stdout}");
    assert!(stdout.contains("assembly_corpus=retained"), "{stdout}");
    print!("{stdout}");
}

fn compile_assembly(
    output: &Path,
    source: &str,
    assembly: &str,
) -> std::io::Result<std::process::Output> {
    Command::new(CLANG)
        .current_dir(output)
        .arg("-std=c11")
        .args(C_FLAGS)
        .args(["-S", source, "-o", assembly])
        .output()
}

fn fixture() -> Result<Vec<translator::DecodedFunction>, translator::TranslateError> {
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
typedef struct Sample { double ns; uint64_t checksum; } Sample;
static volatile uint64_t consumed;
int lx_return(Cpu *c,uint64_t slot,uint64_t back,uint64_t site){(void)slot;(void)back;lx_unsupported(c,site,8);return 1;}
static uint64_t rol(uint64_t v,unsigned n){return (v<<n)|(v>>(64-n));}
__declspec(noinline) static Sample run(GuestFn fn,uint64_t seed) {
  LARGE_INTEGER hz,a,b; Cpu c={0}; uint64_t q=seed,sum=0;
  QueryPerformanceFrequency(&hz); QueryPerformanceCounter(&a);
  for(unsigned i=0;i<2000000;i++) {
    q=q*0x9e3779b97f4a7c15ull+0xd1b54a32d192ed03ull;
    c.gpr[0]=q;c.gpr[1]=q^(q>>17);c.gpr[2]=~q;c.gpr[3]=rol(q,23);c.rflags=2;
    fn(&c);sum^=c.gpr[0]+rol(c.gpr[2],(i&31)+1)+(c.rflags&0x8c5)+c.rip;
  }
  QueryPerformanceCounter(&b);consumed^=sum;
  Sample s={(double)(b.QuadPart-a.QuadPart)*1e9/hz.QuadPart/6000000.0,sum};return s;
}
int main(void) {
  uint8_t memory[0x2000]={0}; Cpu c={0};
  c.memory_base=(uint64_t)(uintptr_t)memory; c.memory_size=sizeof(memory);
  c.stack_base=0; c.stack_size=0x100; c.gpr[4]=0x80; c.rflags=2;
  uint64_t a=0x104c,b=0x104d; memcpy(memory+0x1100,&a,8); memcpy(memory+0x1108,&b,8);
  uint64_t outer=0xdead; memcpy(memory+0x80,&outer,8);
  f_1000(&c);
  /* main's last call returns to 0x1020, where the next function adds 5 and returns. */
  Cpu expected={0}; expected.gpr[0]=5; expected.gpr[3]=1; expected.gpr[4]=0x88;
  expected.dispatch_source=0x101b; expected.dispatch_kind=4;
  expected.rip=0xdead; expected.rflags=c.rflags; expected.memory_base=c.memory_base;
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
  Sample warmn=run(native_case,7),warml=run(f_1080,7);if(warmn.checksum!=warml.checksum)return 3;
  double native[7],lifted[7];uint64_t checksum=0;
  for(int i=0;i<7;i++){Sample n,l;if(i&1){l=run(f_1080,7);n=run(native_case,7);}
    else{n=run(native_case,7);l=run(f_1080,7);}if(n.checksum!=l.checksum)return 4;
    native[i]=n.ns;lifted[i]=l.ns;checksum^=n.checksum;}
  for(int i=0;i<7;i++)for(int j=i+1;j<7;j++){if(native[j]<native[i]){double q=native[i];native[i]=native[j];native[j]=q;}
    if(lifted[j]<lifted[i]){double q=lifted[i];lifted[i]=lifted[j];lifted[j]=q;}}
  puts("fixture=byte-identical");puts("benchmark_flags=-O2,-fno-vectorize,-fno-slp-vectorize");
  puts("benchmark_method=noinline-function-pointer,same-inputs,consumed-checksum,alternating-order");
  puts("benchmark_iterations=2000000");puts("benchmark_guest_instructions_per_iteration=3");
  puts("benchmark_trials=7");puts("checksums=equal");puts("assembly_corpus=retained");
  printf("checksum=%016llx\n",(unsigned long long)checksum);
  printf("native_ns_per_instruction=%.3f\n",native[3]);
  printf("generated_c_ns_per_instruction=%.3f\n",lifted[3]);
  printf("generated_c_over_native=%.3f\n",lifted[3]/native[3]);return consumed==0x1234?5:0;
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
  mov rax, [r9]
  mov rbx, [r9+24]
  mov rcx, [r9+8]
  mov rdx, [r9+16]
  add rax, rbx
  adc rax, rcx
  xor rdx, rax
  mov [r9], rax
  mov [r9+16], rdx
  mov qword ptr [r9+128], 0x1089
  pushfq
  pop rax
  mov [r9+136], rax
  pop rbx
  ret
"#
}
