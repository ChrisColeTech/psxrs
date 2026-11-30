#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

/// 0x1000: mov rax,0x1122334455667788; mov rbx,0xffffffff00000005; mov esi,7; mov edx,1;
/// cmp edx,0 (ZF clear); sete al (false: al=0); cmove ebx,esi (false: rbx zero-extended to 5);
/// setne cl (true: cl=1); cmovne rdi,rsi (true: rdi=7); ret.
#[rustfmt::skip]
const CODE: &[u8] = &[
    0x48, 0xb8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11,
    0x48, 0xbb, 0x05, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff,
    0xbe, 0x07, 0x00, 0x00, 0x00,
    0xba, 0x01, 0x00, 0x00, 0x00,
    0x83, 0xfa, 0x00,
    0x0f, 0x94, 0xc0,
    0x0f, 0x44, 0xde,
    0x0f, 0x95, 0xc1,
    0x48, 0x0f, 0x45, 0xfe,
    0xc3,
];

fn chunk() -> String {
    let end = 0x1000 + CODE.len() as u64;
    let function = decode_function_in_image("conditional", CODE, 0x1000, 0x1000, end).unwrap();
    emit_chunks(&[function], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c
}

/// SETcc and CMOVcc write their destination unconditionally: the condition selects the value.
#[test]
fn conditional_writes_store_whatever_the_condition() {
    let c = chunk();
    assert!(!c.contains("if(lx_cond("), "{c}");
    assert!(c.contains("(lx_cond(&F,LX_E)?1ull:0ull)"), "{c}");
    assert!(c.contains("(lx_cond(&F,LX_NE)?1ull:0ull)"), "{c}");
}

/// Executed: a false SETcc clears its byte, a false 32-bit CMOVcc still zero-extends, and true
/// conditions write as before. Before the fix rax kept 0x88 and rbx its upper half.
#[test]
fn false_conditions_clear_and_zero_extend() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/conditional-writes");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), chunk()).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("conditional_writes.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args(["-std=c11", "-O2", "chunk.c", "harness.c", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&executable).output().unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{stdout}");
    assert!(
        stdout.contains("rax=1122334455667700 rbx=5 rcx=ff01 rdi=7 rip=dead"),
        "{stdout}"
    );
}

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
int main(void) {
  uint8_t memory[0x200] = {0}; Cpu c = {0}; uint64_t back = 0xdead;
  memcpy(memory + 0x100, &back, 8); c.memory_base = (uint64_t)(uintptr_t)memory;
  c.memory_size = sizeof(memory); c.gpr[4] = 0x100; c.gpr[1] = 0xff00; c.gpr[7] = 0x1234;
  c.rflags = 2;
  f_1000(&c);
  printf("rax=%llx rbx=%llx rcx=%llx rdi=%llx rip=%llx\n", (unsigned long long)c.gpr[0],
         (unsigned long long)c.gpr[3], (unsigned long long)c.gpr[1],
         (unsigned long long)c.gpr[7], (unsigned long long)c.rip);
  return c.halted ? 1 : 0;
}
"#;
