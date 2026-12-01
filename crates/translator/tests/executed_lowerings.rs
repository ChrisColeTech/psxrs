#![allow(clippy::unwrap_used)]

//! Executed fixture (opt-in, `PSXRS_LIFT_PROBE`: it compiles the emitted C with llvm-mingw's
//! clang) for lowerings the default run only checks as emitted text: `addsubpd`, the saturating
//! byte and word adds and subtracts, `sfence`, `crc32`, a 32-byte `vmovups` store and
//! `maskmovdqu`.

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

/// rsi = 0x200 (data), rdi = 0x2c0 (the masked store's target). See `HARNESS` for the data.
#[rustfmt::skip]
const CODE: &[u8] = &[
    0x66, 0x0f, 0x10, 0x06,                         // movupd xmm0,[rsi]        {1.5, 2.25}
    0x66, 0x0f, 0x10, 0x4e, 0x10,                   // movupd xmm1,[rsi+0x10]   {0.5, 0.25}
    0x66, 0x0f, 0xd0, 0xc1,                         // addsubpd xmm0,xmm1
    0x66, 0x0f, 0x11, 0x46, 0x40,                   // movupd [rsi+0x40],xmm0
    0xf3, 0x0f, 0x6f, 0x56, 0x20,                   // movdqu xmm2,[rsi+0x20]   bytes 0x80
    0xf3, 0x0f, 0x6f, 0x5e, 0x30,                   // movdqu xmm3,[rsi+0x30]   bytes 0x7f
    0x66, 0x0f, 0x6f, 0xe2,                         // movdqa xmm4,xmm2
    0x66, 0x0f, 0xed, 0xe3,                         // paddsw xmm4,xmm3
    0xf3, 0x0f, 0x7f, 0x66, 0x50,                   // movdqu [rsi+0x50],xmm4
    0x66, 0x0f, 0x6f, 0xea,                         // movdqa xmm5,xmm2
    0x66, 0x0f, 0xe9, 0xeb,                         // psubsw xmm5,xmm3
    0xf3, 0x0f, 0x7f, 0x6e, 0x60,                   // movdqu [rsi+0x60],xmm5
    0x66, 0x0f, 0x6f, 0xf2,                         // movdqa xmm6,xmm2
    0x66, 0x0f, 0xec, 0xf3,                         // paddsb xmm6,xmm3
    0xf3, 0x0f, 0x7f, 0x76, 0x70,                   // movdqu [rsi+0x70],xmm6
    0x66, 0x0f, 0x6f, 0xfa,                         // movdqa xmm7,xmm2
    0x66, 0x0f, 0xe8, 0xfb,                         // psubsb xmm7,xmm3
    0xf3, 0x0f, 0x7f, 0xbe, 0x80, 0x00, 0x00, 0x00, // movdqu [rsi+0x80],xmm7
    0x0f, 0xae, 0xf8,                               // sfence
    0xb9, 0x61, 0x00, 0x00, 0x00,                   // mov ecx,0x61
    0x31, 0xc0,                                     // xor eax,eax
    0xf2, 0x0f, 0x38, 0xf0, 0xc1,                   // crc32 eax,cl
    0x89, 0x86, 0x90, 0x00, 0x00, 0x00,             // mov [rsi+0x90],eax
    0x48, 0xb9, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, // mov rcx,0x0807060504030201
    0xf2, 0x48, 0x0f, 0x38, 0xf1, 0xc1,             // crc32 rax,rcx
    0x48, 0x89, 0x86, 0x98, 0x00, 0x00, 0x00,       // mov [rsi+0x98],rax
    0xc5, 0xfc, 0x10, 0x06,                         // vmovups ymm0,[rsi]
    0xc5, 0xfc, 0x11, 0x86, 0xa0, 0x00, 0x00, 0x00, // vmovups [rsi+0xa0],ymm0
    0xf3, 0x0f, 0x6f, 0x8e, 0xd0, 0x00, 0x00, 0x00, // movdqu xmm1,[rsi+0xd0]   the mask
    0xf3, 0x0f, 0x6f, 0x86, 0xe0, 0x00, 0x00, 0x00, // movdqu xmm0,[rsi+0xe0]   0x10..0x1f
    0x66, 0x0f, 0xf7, 0xc1,                         // maskmovdqu xmm0,xmm1
    0x48, 0x83, 0xc8, 0xff,                         // or rax,-1
    0x48, 0x83, 0xc9, 0xff,                         // or rcx,-1
    0x0f, 0x01, 0xf9,                               // rdtscp
    0xc3,
];

/// CRC-32C (reflected 0x82F63B78) of `bytes` continuing from `crc`, as the instruction does.
fn crc32c(mut crc: u32, bytes: &[u8]) -> u32 {
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0x82F6_3B78 & 0u32.wrapping_sub(crc & 1));
        }
    }
    crc
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_lowerings_compute_what_the_instructions_do() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let end = 0x1000 + CODE.len() as u64;
    let function = decode_function_in_image("lowerings", CODE, 0x1000, 0x1000, end).unwrap();
    let chunk = emit_chunks(&[function], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/executed-lowerings");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), chunk).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("executed_lowerings.exe");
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
    assert!(run.status.success(), "{stdout}");

    let doubles = |values: &[f64]| -> String {
        values
            .iter()
            .map(|value| hex(&value.to_le_bytes()))
            .collect()
    };
    let first = crc32c(0, &[0x61]);
    let second = crc32c(first, &0x0807_0605_0403_0201u64.to_le_bytes());
    let masked: Vec<u8> = (0..16u8)
        .map(|index| if index % 2 == 0 { 0x10 + index } else { 0xee })
        .collect();
    for (name, expected) in [
        ("addsubpd", doubles(&[1.5 - 0.5, 2.25 + 0.25])),
        ("paddsw", "ffff".repeat(8)),
        ("psubsw", "0080".repeat(8)),
        ("paddsb", "ff".repeat(16)),
        ("psubsb", "80".repeat(16)),
        ("crc32", hex(&first.to_le_bytes())),
        ("crc32q", hex(&u64::from(second).to_le_bytes())),
        ("ymmstore", doubles(&[1.5, 2.25, 0.5, 0.25])),
        ("maskmovdqu", hex(&masked)),
        ("rdtscp", "counter-and-zero-extended".to_owned()),
        ("rip", "dead".to_owned()),
    ] {
        let line = format!("{name}={expected}");
        let printed = stdout.lines().any(|printed| printed.trim_end() == line);
        assert!(printed, "expected {line}, got:\n{stdout}");
    }
}

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
static uint8_t memory[0x400];
static void show(const char *name, size_t at, size_t n) {
  printf("%s=", name); for (size_t i = 0; i < n; i++) printf("%02x", memory[at + i]); printf("\n");
}
int main(void) {
  Cpu c = {0}; uint64_t back = 0xdead; double a[4] = {1.5, 2.25, 0.5, 0.25};
  memcpy(memory + 0x100, &back, 8); memcpy(memory + 0x200, a, sizeof a);
  memset(memory + 0x220, 0x80, 16); memset(memory + 0x230, 0x7f, 16);
  memset(memory + 0x2a0, 0xcc, 32); memset(memory + 0x2c0, 0xee, 16);
  for (int i = 0; i < 16; i++) { memory[0x2d0 + i] = i % 2 ? 0x7f : 0x80; memory[0x2e0 + i] = 0x10 + i; }
  c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof(memory);
  c.gpr[4] = 0x100; c.gpr[6] = 0x200; c.gpr[7] = 0x2c0; c.rflags = 2; c.mxcsr = 0x1f80;
  f_1000(&c);
  show("addsubpd", 0x240, 16); show("paddsw", 0x250, 16); show("psubsw", 0x260, 16);
  show("paddsb", 0x270, 16); show("psubsb", 0x280, 16); show("crc32", 0x290, 4);
  show("crc32q", 0x298, 8); show("ymmstore", 0x2a0, 32); show("maskmovdqu", 0x2c0, 16);
  int counted = (c.gpr[0] | c.gpr[2]) != 0 && !(c.gpr[0] >> 32) && !(c.gpr[1] >> 32) && !(c.gpr[2] >> 32);
  printf("rdtscp=%s\n", counted ? "counter-and-zero-extended" : "wrong");
  printf("rip=%llx\n", (unsigned long long)c.rip);
  return c.halted ? 1 : 0;
}
"#;
