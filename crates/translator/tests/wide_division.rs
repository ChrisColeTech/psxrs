#![allow(clippy::unwrap_used)]

//! A 32-bit `idiv`'s dividend is RDX:RAX as a *signed* 64-bit value. It was widened to
//! `__int128` unsigned, so a negative dividend became a huge positive one and every such
//! division looked like a quotient that did not fit, stopping the run with a divide error.
//! `First Light`'s `idiv %edi` at 0x1408c35df (a truncation of a double, then a signed divide)
//! hit it on a worker thread. The emitted text is checked; `PSXRS_LIFT_PROBE` compiles and runs
//! it, dividing -16000 by 375488 (quotient 0, remainder -16000).

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[rustfmt::skip]
const CODE: &[u8] = &[
    0xb8, 0xc0, 0xc1, 0xff, 0xff, // mov eax,-16000
    0x99,                         // cdq            RDX:RAX = -16000
    0xb9, 0x00, 0xbb, 0x05, 0x00, // mov ecx,375488
    0xf7, 0xf9,                   // idiv ecx       eax = 0, edx = -16000
    0x89, 0x06,                   // mov [rsi],eax
    0x89, 0x56, 0x04,             // mov [rsi+4],edx
    0xc3,
];

fn chunk() -> String {
    let end = 0x1000 + CODE.len() as u64;
    let function = decode_function_in_image("division", CODE, 0x1000, 0x1000, end).unwrap();
    emit_chunks(&[function], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c
}

#[test]
fn a_negative_32_bit_dividend_is_sign_extended() {
    let chunk = chunk();
    let division = chunk
        .lines()
        .find(|line| line.contains("rem=") && line.contains("lx_unsupported"))
        .expect("an idiv");
    let dividend = "(__int128)(int64_t)(((__uint128_t)(r2&lx_mask(32))<<32)|(r0&lx_mask(32)))";
    assert!(division.contains(dividend), "{division}");
}

#[test]
fn the_32_bit_division_computes_what_the_instruction_does() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/executed-wide-division");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), chunk()).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("executed_wide_division.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args(["-std=c11", "-O2", "chunk.c", "harness.c", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&compile.stderr);
    assert!(compile.status.success(), "{errors}");
    let run = Command::new(&executable).output().unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    // -16000 / 375488 = 0 rem -16000: eax = 0, edx = 0xffffc180, and no divide error.
    let expected = "words=00000000,ffffc180 halted=0";
    assert_eq!(stdout.trim_end(), expected);
}

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
static uint8_t memory[0x400];
int main(void) {
  Cpu c = {0}; uint64_t back = 0xdead; uint32_t words[2];
  memcpy(memory + 0x100, &back, 8);
  c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof(memory);
  c.gpr[4] = 0x100; c.gpr[6] = 0x200; c.rflags = 2; c.mxcsr = 0x1f80;
  f_1000(&c);
  memcpy(words, memory + 0x200, sizeof words);
  printf("words=%08x,%08x halted=%u\n", words[0], words[1], c.halted);
  return 0;
}
"#;
