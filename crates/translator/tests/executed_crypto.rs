#![allow(clippy::unwrap_used)]

//! Executed fixture (opt-in, `PSXRS_LIFT_PROBE`: it compiles the emitted C with llvm-mingw's
//! clang and needs a host CPU with AES-NI, PCLMULQDQ, SHA-NI, VAES and VPCLMULQDQ) for the
//! crypto lowerings. The lifted code (`data/crypto_fixture.s`, assembled into
//! `data/crypto_fixture.bin`) runs every instruction on the same inputs; the harness runs the
//! host's own instructions through the compiler intrinsics on those inputs and compares every
//! output byte, for 2,000 random inputs. The portable helpers never use the host extensions, so
//! the host CPU is an independent oracle.

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const CODE: &[u8] = include_bytes!("data/crypto_fixture.bin");

#[test]
fn the_crypto_lowerings_match_the_host_instructions() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let end = 0x1000 + CODE.len() as u64;
    let function = decode_function_in_image("crypto", CODE, 0x1000, 0x1000, end).unwrap();
    let chunk = emit_chunks(&[function], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c;
    assert!(!chunk.contains("lx_unsupported(c,0x1"), "{chunk}");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/executed-crypto");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), chunk).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("executed_crypto.exe");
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
    assert!(
        stdout.contains("crypto=ok rounds=2000 outputs=24"),
        "{stdout}"
    );
}

/// Inputs: A at 0x200 (32 bytes), B at 0x220 (32 bytes), XMM0's value at 0x240. Outputs from
/// 0x280 as the fixture stores them. `expect` is the same list through the host's instructions.
const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
static uint8_t memory[0x800];
static uint64_t seed = 0x243f6a8885a308d3ull;
static uint8_t next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return (uint8_t)(seed >> 24); }
#define X __attribute__((target("aes,pclmul,sha,vaes,vpclmulqdq,avx2,sse4.1")))
X static void put(uint8_t *o, size_t at, __m128i v) { _mm_storeu_si128((__m128i *)(o + at), v); }
X static void put2(uint8_t *o, size_t at, __m256i v) { _mm256_storeu_si256((__m256i *)(o + at), v); }
X static void expect(const uint8_t *m, uint8_t *o) {
  __m128i a = _mm_loadu_si128((const __m128i *)(m + 0x200)), b = _mm_loadu_si128((const __m128i *)(m + 0x220));
  __m128i k = _mm_loadu_si128((const __m128i *)(m + 0x240));
  __m256i A = _mm256_loadu_si256((const __m256i *)(m + 0x200)), B = _mm256_loadu_si256((const __m256i *)(m + 0x220));
  put(o, 0x80, _mm_aesenc_si128(a, b)); put(o, 0x90, _mm_aesenclast_si128(a, b));
  put(o, 0xa0, _mm_aesdec_si128(a, b)); put(o, 0xb0, _mm_aesdeclast_si128(a, b));
  put(o, 0xc0, _mm_aesimc_si128(a)); put(o, 0xd0, _mm_aeskeygenassist_si128(a, 0x1b));
  put(o, 0xe0, _mm_clmulepi64_si128(a, b, 0x00)); put(o, 0xf0, _mm_clmulepi64_si128(a, b, 0x11));
  put(o, 0x100, _mm_clmulepi64_si128(a, b, 0x10));
  put2(o, 0x120, _mm256_aesenc_epi128(A, B)); put2(o, 0x140, _mm256_aesdeclast_epi128(A, B));
  put2(o, 0x160, _mm256_clmulepi64_epi128(A, B, 0x01));
  put2(o, 0x180, _mm256_zextsi128_si256(_mm_aesenclast_si128(a, b)));
  put(o, 0x1a0, _mm_sha1rnds4_epu32(a, b, 0)); put(o, 0x1b0, _mm_sha1rnds4_epu32(a, b, 1));
  put(o, 0x1c0, _mm_sha1rnds4_epu32(a, b, 2)); put(o, 0x1d0, _mm_sha1rnds4_epu32(a, b, 3));
  put(o, 0x1e0, _mm_sha1nexte_epu32(a, b)); put(o, 0x1f0, _mm_sha1msg1_epu32(a, b));
  put(o, 0x200, _mm_sha1msg2_epu32(a, b)); put(o, 0x210, _mm_sha256rnds2_epu32(a, b, k));
  put(o, 0x220, _mm_sha256msg1_epu32(a, b)); put(o, 0x230, _mm_sha256msg2_epu32(a, b));
}
int main(void) {
  static const struct { const char *name; size_t at, n; } outs[] = {
    {"aesenc",0x80,16},{"aesenclast",0x90,16},{"aesdec",0xa0,16},{"aesdeclast",0xb0,16},{"aesimc",0xc0,16},
    {"aeskeygenassist",0xd0,16},{"pclmul00",0xe0,16},{"pclmul11",0xf0,16},{"pclmul10",0x100,16},
    {"vaesenc",0x120,32},{"vaesdeclast",0x140,32},{"vpclmul01",0x160,32},{"vaesenclast-xmm",0x180,32},
    {"sha1rnds4-0",0x1a0,16},{"sha1rnds4-1",0x1b0,16},{"sha1rnds4-2",0x1c0,16},{"sha1rnds4-3",0x1d0,16},
    {"sha1nexte",0x1e0,16},{"sha1msg1",0x1f0,16},{"sha1msg2",0x200,16},{"sha256rnds2",0x210,16},
    {"sha256msg1",0x220,16},{"sha256msg2",0x230,16},{"end",0x240,0}};
  int rounds = 2000, count = (int)(sizeof outs / sizeof outs[0]);
  for (int round = 0; round < rounds; round++) {
    uint8_t want[0x280] = {0}; Cpu c = {0}; uint64_t back = 0xdead;
    memset(memory, 0, sizeof memory); memcpy(memory + 0x100, &back, 8);
    for (int i = 0; i < 0x50; i++) memory[0x200 + i] = round ? next() : (uint8_t)(i * 7 + 1);
    expect(memory, want);
    c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof(memory);
    c.gpr[4] = 0x100; c.gpr[6] = 0x200; c.rflags = 2; c.mxcsr = 0x1f80;
    f_1000(&c);
    if (c.halted || c.rip != 0xdead) { printf("halted round=%d rip=%llx\n", round, (unsigned long long)c.rip); return 1; }
    for (int k = 0; k < count; k++) if (memcmp(memory + 0x200 + outs[k].at, want + outs[k].at, outs[k].n)) {
      printf("mismatch %s round=%d\n got=", outs[k].name, round);
      for (size_t i = 0; i < outs[k].n; i++) printf("%02x", memory[0x200 + outs[k].at + i]);
      printf("\nwant="); for (size_t i = 0; i < outs[k].n; i++) printf("%02x", want[outs[k].at + i]);
      printf("\n"); return 1; }
  }
  printf("crypto=ok rounds=%d outputs=%d\n", rounds, count);
  return 0;
}
"#;
