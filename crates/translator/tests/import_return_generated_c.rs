#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

/// Regression for the import-return leak (W-BRINGUP milestone 3): a guest function with no frame
/// pointer calls a host import three times, then restores rsp with `add rsp` and `pop` and
/// returns. The harness serves the import exactly as the lift runner does, through
/// `lx_import_return`; rsp, rbx, rax and the return address must all come back right.
///   0x1000 push rbx; sub rsp,0x20; call 0x2000 x3; add rsp,0x20; pop rbx; ret
#[test]
fn frameless_code_survives_repeated_import_calls() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/import-return");
    std::fs::create_dir_all(&output).unwrap();
    let mut code = vec![0x53, 0x48, 0x83, 0xec, 0x20];
    for _ in 0..3 {
        let next = 0x1000 + code.len() as i32 + 5;
        code.push(0xe8);
        code.extend((0x2000 - next).to_le_bytes());
    }
    code.extend([0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3]);
    let end = 0x1000 + code.len() as u64;
    let function = decode_function_in_image("frameless", &code, 0x1000, 0x1000, end).unwrap();
    let chunks = emit_chunks(&[function], &EmitOptions::default()).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), &chunks[0].c).unwrap();
    std::fs::write(output.join("harness.c"), HARNESS).unwrap();
    let executable = output.join("import_return.exe");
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
    assert!(
        run.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        stdout.contains("imports=3 rsp=108 rip=dead rbx=77 rax=3"),
        "{stdout}"
    );
}

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
static int imports;
void lx_dispatch(Cpu *c) {
  if (c->rip != 0x2000ull) { lx_unsupported(c, c->rip, 6); return; }
  imports++; c->gpr[0] += 1; c->gpr[3] = 0x5555; lx_import_return(c);
}
/* An import must come back to its caller, as the call checks. */
int lx_return(Cpu *c, uint64_t slot, uint64_t back, uint64_t site) {
  (void)slot; (void)back; lx_unsupported(c, site, 8); return 1;
}
int main(void) {
  uint8_t memory[0x200] = {0}; Cpu c = {0}; uint64_t back = 0xdead;
  memcpy(memory + 0x100, &back, 8); c.memory_base = (uint64_t)(uintptr_t)memory;
  c.memory_size = sizeof(memory); c.gpr[4] = 0x100; c.gpr[3] = 0x77; c.rflags = 2;
  f_1000(&c);
  printf("imports=%d rsp=%llx rip=%llx rbx=%llx rax=%llx\n", imports,
         (unsigned long long)c.gpr[4], (unsigned long long)c.rip,
         (unsigned long long)c.gpr[3], (unsigned long long)c.gpr[0]);
  return c.halted ? 1 : 0;
}
"#;
