#![allow(clippy::unwrap_used)]

//! Executed fixture (opt-in, `PSXRS_LIFT_PROBE`: it compiles the emitted C with llvm-mingw's
//! clang and needs a host CPU with BMI2, ADX and CLWB) for the instructions the first PS5 build
//! named: BMI2, ADX, `clzero`, the cache hints, `ficom`/`ficomp` and `ffree`. The harness runs
//! the very same code bytes (`data/bmi2_fixture.s` -> `bmi2_fixture.bin`) on the host CPU from
//! executable memory and compares every result with the lifted run, for 2,000 random inputs:
//! values, the flags each instruction defines, the x87 condition codes, top of stack and tag
//! word. `clzero` is AMD-only, so the host copy has it replaced by NOPs and the harness zeroes
//! the 64-byte line holding rax itself, as AMD's manual defines the instruction.

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const CODE: &[u8] = include_bytes!("data/bmi2_fixture.bin");

#[test]
fn the_bmi2_adx_and_cache_lowerings_match_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let end = 0x1000 + CODE.len() as u64;
    let function = decode_function_in_image("bmi2", CODE, 0x1000, 0x1000, end).unwrap();
    let chunk = emit_chunks(&[function], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c;
    assert!(!chunk.contains("lx_unsupported(c,0x1"), "{chunk}");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/executed-bmi2");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), chunk).unwrap();
    std::fs::write(output.join("fixture.bin"), CODE).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("executed_bmi2.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args(["-std=gnu11", "-O2", "chunk.c", "harness.c", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&compile.stderr);
    assert!(compile.status.success(), "{errors}");
    let run = Command::new(&executable)
        .current_dir(&output)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{stdout}");
    assert!(stdout.contains("bmi2=ok rounds=2000 fields=37"), "{stdout}");
}

/// Each field: name, offset from the data base, a mask of the bits compared (the flag words
/// keep only the flags the instruction defines; the status words C0, C2 and C3).
const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
static uint8_t memory[0x800];
static uint64_t seed = 0x13198a2e03707344ull;
static uint64_t next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }
static void native(void *code, uint8_t *data) {
  __asm__ volatile("call *%0\n\tfninit" : : "r"(code), "S"(data)
    : "rax", "rbx", "rcx", "rdx", "r8", "r9", "r10", "r11", "cc", "memory");
}
int main(void) {
  static const struct { const char *name; size_t at; uint64_t mask; } f[] = {
    {"mulx-hi",0x40,~0ull},{"mulx-lo",0x48,~0ull},{"mulx32-hi",0x50,~0ull},{"mulx32-lo",0x58,~0ull},
    {"mulx-same",0x60,~0ull},{"rorx",0x68,~0ull},{"rorx32-0",0x70,~0ull},{"rorx32-31",0x78,~0ull},
    {"shlx",0x80,~0ull},{"shrx",0x88,~0ull},{"sarx",0x90,~0ull},{"shlx32",0x98,~0ull},
    {"shrx32",0xa0,~0ull},{"sarx32",0xa8,~0ull},{"bzhi",0xb0,~0ull},{"bzhi-flags",0xb8,0x8c1},
    {"bzhi32",0xc0,~0ull},{"bzhi32-flags",0xc8,0x8c1},{"pext",0xd0,~0ull},{"pdep",0xd8,~0ull},
    {"pext32",0xe0,~0ull},{"pdep32",0xe8,~0ull},{"adcx",0xf0,~0ull},{"adox",0xf8,~0ull},
    {"adx-flags",0x100,0x8d5},{"adcx32",0x108,~0ull},{"adox32",0x110,~0ull},{"adx32-flags",0x118,0x8d5},
    {"ficom",0x120,0x4500},{"ficomp",0x128,0x4500},{"x87-top",0x134,0x3800},{"x87-tag",0x138,0xffff},
    {"clzero-before",0x178,~0ull},{"clzero-0",0x180,~0ull},{"clzero-1",0x1a0,~0ull},
    {"clzero-2",0x1b8,~0ull},{"clzero-after",0x1c0,~0ull}};
  int rounds = 2000, count = (int)(sizeof f / sizeof f[0]);
  FILE *file = fopen("fixture.bin", "rb"); if (!file) { printf("no fixture\n"); return 1; }
  uint8_t *code = VirtualAlloc(0, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
  size_t length = fread(code, 1, 0x1000, file); fclose(file); if (!length) return 1;
  int patched = 0;
  for (size_t i = 0; i + 3 <= length; i++) if (code[i] == 0x0f && code[i + 1] == 0x01 && code[i + 2] == 0xfc) {
    memset(code + i, 0x90, 3); patched++; }
  if (patched != 1) { printf("clzero sites=%d\n", patched); return 1; }
  for (int round = 0; round < rounds; round++) {
    static uint8_t host[0x400]; Cpu c = {0}; uint64_t back = 0xdead, in[4];
    for (int i = 0; i < 4; i++) in[i] = next();
    if (round % 4 == 1) in[3] &= 0x7f;          /* shift and index counts near the width */
    if (round % 8 == 2) in[1] = in[0];
    if (round == 0) { in[0] = ~0ull; in[1] = ~0ull; in[2] = ~0ull; in[3] = 64; }
    double value = (double)((int)(next() % 7) - 3); int32_t other = (int)(next() % 7) - 3;
    memset(host, 0xff, sizeof host); memcpy(host, in, 32); memcpy(host + 0x20, &value, 8);
    memset(host + 0x28, 0, 8); memcpy(host + 0x28, &other, 4);
    memset(memory, 0, sizeof memory); memcpy(memory + 0x200, host, sizeof host);
    memcpy(memory + 0x100, &back, 8);
    native(code, host);
    memset(host + (0x1a5 & ~63), 0, 64);        /* clzero with rax = base + 0x1a5 */
    c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof(memory);
    c.gpr[4] = 0x100; c.gpr[6] = 0x200; c.rflags = 2; c.mxcsr = 0x1f80;
    c.x87.control = 0x37f; c.x87.tag = 0xffff;
    f_1000(&c);
    if (c.halted || c.rip != 0xdead) { printf("halted round=%d rip=%llx\n", round, (unsigned long long)c.rip); return 1; }
    for (int k = 0; k < count; k++) { uint64_t got, want;
      memcpy(&got, memory + 0x200 + f[k].at, 8); memcpy(&want, host + f[k].at, 8);
      if ((got ^ want) & f[k].mask) {
        printf("mismatch %s round=%d got=%llx want=%llx in=%llx %llx %llx %llx v=%g o=%d\n", f[k].name, round,
          (unsigned long long)(got & f[k].mask), (unsigned long long)(want & f[k].mask), (unsigned long long)in[0],
          (unsigned long long)in[1], (unsigned long long)in[2], (unsigned long long)in[3], value, other);
        return 1; } }
  }
  printf("bmi2=ok rounds=%d fields=%d\n", rounds, count);
  return 0;
}
"#;
