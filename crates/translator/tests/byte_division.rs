#![allow(clippy::unwrap_used)]

//! The byte forms of `div` and `idiv` divide AX and leave the quotient in AL and the remainder
//! in AH; rDX takes no part. They were lowered like the wider forms (rDX:rAX, remainder in rDX),
//! so Gnmx's `initializeInputsCache` in Neptunia x SK (`div r10b` at 0x14088b1f1, DL holding the
//! usage type) computed chunk 64 for constant-buffer slot 0 and overwrote the type with the
//! remainder; the draw then read the buffer from a null chunk (W-X6: the read of guest 0xc).
//! The default run checks the emitted text; with `PSXRS_LIFT_PROBE` the C is compiled and run.

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[rustfmt::skip]
const CODE: &[u8] = &[
    0xb8, 0x05, 0x01, 0x00, 0x00, // mov eax,0x105   AX = 261
    0xba, 0x07, 0x00, 0x00, 0x00, // mov edx,7       rDX is not an operand
    0xb1, 0x08,                   // mov cl,8
    0xf6, 0xf1,                   // div cl          AL = 32, AH = 5
    0x89, 0x06,                   // mov [rsi],eax
    0x89, 0x56, 0x04,             // mov [rsi+4],edx
    0xb8, 0x9c, 0xff, 0x00, 0x00, // mov eax,0xff9c  AX = -100
    0xb1, 0x07,                   // mov cl,7
    0xf6, 0xf9,                   // idiv cl         AL = -14, AH = -2
    0x89, 0x46, 0x08,             // mov [rsi+8],eax
    0x89, 0x56, 0x0c,             // mov [rsi+0xc],edx
    0xb8, 0x00, 0x08, 0x00, 0x00, // mov eax,0x800   2048 / 8 does not fit AL
    0xb1, 0x08,                   // mov cl,8
    0xf6, 0xf1,                   // div cl          the divide error: the run stops here
    0xc7, 0x46, 0x10, 0x01, 0x00, 0x00, 0x00, // mov dword [rsi+0x10],1   never reached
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
fn byte_division_uses_ax_and_leaves_rdx_alone() {
    let chunk = chunk();
    let divisions: Vec<&str> = chunk
        .lines()
        .filter(|line| line.contains("rem=") && line.contains("lx_unsupported"))
        .collect();
    assert_eq!(divisions.len(), 3, "{chunk}");
    for line in divisions {
        // The divide error publishes every register; the division itself never names rDX.
        let division = line.replace("c->gpr[2]=r2;", "");
        assert!(!division.contains("r2"), "rDX takes no part: {line}");
        assert!(line.contains("lx_mask(16)"), "the dividend is AX: {line}");
        assert!(
            line.contains("((rem&lx_mask(8))<<8)"),
            "the remainder is AH: {line}"
        );
    }
}

#[test]
fn byte_division_computes_what_the_instructions_do() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/executed-byte-division");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), chunk()).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("executed_byte_division.exe");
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
    // div: 261 / 8 = 32 rem 5, eax = 0x0520; idiv: -100 / 7 = -14 rem -2, eax = 0xfef2; rdx = 7
    // after both; the third division overflows AL and stops the run before the last store.
    let expected = "words=00000520,00000007,0000fef2,00000007,00000000 halted=1 at=1029 class=4";
    assert_eq!(stdout.trim_end(), expected);
}

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
static uint8_t memory[0x400];
int main(void) {
  Cpu c = {0}; uint64_t back = 0xdead; uint32_t words[5];
  memcpy(memory + 0x100, &back, 8);
  c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof(memory);
  c.gpr[4] = 0x100; c.gpr[6] = 0x200; c.rflags = 2; c.mxcsr = 0x1f80;
  f_1000(&c);
  memcpy(words, memory + 0x200, sizeof words);
  printf("words=%08x,%08x,%08x,%08x,%08x halted=%u at=%llx class=%u\n", words[0], words[1],
         words[2], words[3], words[4], c.halted, (unsigned long long)c.unsupported_address,
         c.unsupported_class);
  return 0;
}
"#;
