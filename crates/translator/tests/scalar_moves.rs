#![allow(clippy::unwrap_used)]

//! A scalar moved into an XMM register from memory or a general register, and `movq` between
//! two XMM registers, zero the rest of the register's low 128 bits. The lowering wrote only
//! the scalar's bytes, so in Neptunia x SK `vmovq xmm0, [rip+..]` (0x1406c0182) followed by a
//! 16-byte store built a member-function pair whose adjustment was whatever xmm0 held before
//! (the allocator's 0xaf fill), and the thread it started ran with a wild `this` (W-X6: the
//! fault of thread 73 after the first submit).
//! The default run checks the emitted text; with `PSXRS_LIFT_PROBE` the C is compiled and run.

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[rustfmt::skip]
const CODE: &[u8] = &[
    0xb8, 0x44, 0x33, 0x22, 0x11, // mov eax,0x11223344
    0x66, 0x0f, 0x76, 0xc0,       // pcmpeqd xmm0,xmm0        every register starts as ones
    0xf3, 0x0f, 0x7e, 0x06,       // movq xmm0,[rsi]          a load: bytes 8-15 become zero
    0xf3, 0x0f, 0x7f, 0x46, 0x10, // movdqu [rsi+0x10],xmm0
    0x66, 0x0f, 0x76, 0xc9,       // pcmpeqd xmm1,xmm1
    0x66, 0x0f, 0x6e, 0xc8,       // movd xmm1,eax            from a register: bytes 4-15 zero
    0xf3, 0x0f, 0x7f, 0x4e, 0x20, // movdqu [rsi+0x20],xmm1
    0x66, 0x0f, 0x76, 0xd2,       // pcmpeqd xmm2,xmm2
    0xf3, 0x0f, 0x10, 0x16,       // movss xmm2,[rsi]         a load: bytes 4-15 zero
    0xf3, 0x0f, 0x7f, 0x56, 0x30, // movdqu [rsi+0x30],xmm2
    0x66, 0x0f, 0x76, 0xdb,       // pcmpeqd xmm3,xmm3
    0xf3, 0x0f, 0x7e, 0xd9,       // movq xmm3,xmm1           between registers: bytes 8-15 zero
    0xf3, 0x0f, 0x7f, 0x5e, 0x40, // movdqu [rsi+0x40],xmm3
    0x66, 0x0f, 0x76, 0xe4,       // pcmpeqd xmm4,xmm4
    0xc5, 0xfa, 0x7e, 0x26,       // vmovq xmm4,[rsi]         the title's form
    0xf3, 0x0f, 0x7f, 0x66, 0x50, // movdqu [rsi+0x50],xmm4
    0x66, 0x0f, 0x76, 0xed,       // pcmpeqd xmm5,xmm5
    0xf3, 0x0f, 0x10, 0xe9,       // movss xmm5,xmm1          between registers: the rest stays
    0xf3, 0x0f, 0x7f, 0x6e, 0x60, // movdqu [rsi+0x60],xmm5
    0xc3,
];

fn chunk() -> String {
    let end = 0x1000 + CODE.len() as u64;
    let function = decode_function_in_image("scalars", CODE, 0x1000, 0x1000, end).unwrap();
    emit_chunks(&[function], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c
}

#[test]
fn scalar_moves_into_a_register_clear_the_rest_of_it() {
    let chunk = chunk();
    let clears: Vec<&str> = chunk
        .lines()
        .filter(|line| line.contains("lx_vec_clear_from("))
        .collect();
    assert_eq!(clears.len(), 5, "every form but movss between registers");
    assert!(clears[0].contains("lx_vec_clear_from(c,0,8)"), "{clears:?}");
    assert!(clears[1].contains("lx_vec_clear_from(c,1,4)"), "{clears:?}");
    assert!(clears[2].contains("lx_vec_clear_from(c,2,4)"), "{clears:?}");
    assert!(clears[3].contains("lx_vec_clear_from(c,3,8)"), "{clears:?}");
    assert!(clears[4].contains("lx_vec_clear_from(c,4,8)"), "{clears:?}");
    assert!(runtime_header().contains("lx_vec_clear_from(Cpu *c,int r,uint32_t n)"));
}

#[test]
fn scalar_moves_compute_what_the_instructions_do() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/executed-scalar-moves");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), chunk()).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("executed_scalar_moves.exe");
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
    // Each line is a register's sixteen bytes as two quadwords, low first.
    let expected = "\
        movq-load 8877665544332211 0000000000000000\n\
        movd-reg 0000000011223344 0000000000000000\n\
        movss-load 0000000044332211 0000000000000000\n\
        movq-reg 0000000011223344 0000000000000000\n\
        vmovq-load 8877665544332211 0000000000000000\n\
        movss-reg ffffffff11223344 ffffffffffffffff\n\
        halted=0";
    assert_eq!(stdout.trim_end().replace("\r\n", "\n"), expected);
}

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
static uint8_t memory[0x400];
int main(void) {
  static const char *names[] = {"movq-load", "movd-reg", "movss-load", "movq-reg",
                                "vmovq-load", "movss-reg"};
  Cpu c = {0}; uint64_t back = 0xdead, source = 0x8877665544332211ull;
  memcpy(memory + 0x100, &back, 8); memcpy(memory + 0x200, &source, 8);
  c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof(memory);
  c.gpr[4] = 0x100; c.gpr[6] = 0x200; c.rflags = 2; c.mxcsr = 0x1f80;
  f_1000(&c);
  for (int i = 0; i < 6; i++) {
    uint64_t pair[2]; memcpy(pair, memory + 0x210 + i * 0x10, 16);
    printf("%s %016llx %016llx\n", names[i], (unsigned long long)pair[0],
           (unsigned long long)pair[1]);
  }
  printf("halted=%u\n", c.halted);
  return 0;
}
"#;
