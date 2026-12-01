#![allow(clippy::unwrap_used)]

//! How much host stack lifted functions use as they dispatch to each other round a loop
//! (W-LIFT5). Opt-in (`PSXRS_LIFT_PROBE`): prints the bytes and asserts only that each loop
//! ended, because a dispatch is not always a tail call yet. The body jumps back to a front
//! function, which runs on into the body, as Tetris Forever's emulator loops do.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];
const LIMIT: Duration = Duration::from_secs(30);

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_fff(Cpu *c);
void f_1000(Cpu *c);
static uintptr_t low;
static unsigned long long count;
void lx_dispatch(Cpu *c) {
  uintptr_t here = (uintptr_t)__builtin_frame_address(0);
  if (here < low) low = here;
  count++;
  switch (c->rip) { case 0xfff: f_fff(c); return; case 0x1000: f_1000(c); return; }
  lx_unsupported(c, c->rip, 6);
}
int main(void) {
  static uint8_t memory[0x1000];
  int halted = 0;
  for (int rounds = 10; rounds <= 1000; rounds *= 10) {
    Cpu c = {0};
    c.memory_base = (uint64_t)(uintptr_t)memory; c.memory_size = sizeof memory;
    c.gpr[4] = 0x800; c.gpr[1] = rounds; c.rflags = 2; c.mxcsr = 0x1f80;
    uintptr_t top = (uintptr_t)__builtin_frame_address(0);
    low = top; count = 0;
    f_1000(&c);
    halted |= c.halted != 0;
    printf("rounds=%d dispatches=%llu stack=%llu\n", rounds, count,
           (unsigned long long)(top - low));
  }
  printf("halted=%d\n", halted);
  return 0;
}
"#;

fn measured(name: &str, first: [u8; 3]) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/stack-growth");
    let folder = folder.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    // The first instruction, then dec ecx; jne front; ret
    let body = [&first[..], &[0xff, 0xc9, 0x75, 0xf8, 0xc3]].concat();
    let functions = [
        decode_function("front", &[0x90], 0xfff, 0x1000).unwrap(),
        decode_function("body", &body, 0x1000, 0x1008).unwrap(),
    ];
    let options = EmitOptions {
        functions_per_chunk: 1,
        ..EmitOptions::default()
    };
    let chunks = emit_chunks(&functions, &options).unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write("psxrs_cpu.h", &runtime_header());
    write("front.c", &chunks[0].c);
    write("body.c", &chunks[1].c);
    write("harness.c", HARNESS);
    let compile = Command::new(CLANG)
        .current_dir(&folder)
        .args(FLAGS)
        .args(["front.c", "body.c", "harness.c", "-o", "stack.exe"])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&compile.stderr);
    assert!(compile.status.success(), "{errors}");
    let mut run = Command::new(folder.join("stack.exe"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while run.try_wait().unwrap().is_none() && started.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = run.kill();
    let output = run.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_stack_a_dispatch_loop_uses() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    // addps xmm0,xmm1, or three nops
    let cases = [
        ("float", [0x0f, 0x58, 0xc1]),
        ("integer", [0x90, 0x90, 0x90]),
    ];
    for (name, first) in cases {
        let report = measured(name, first);
        println!("{name}\n{report}");
        assert!(report.contains("dispatches=1998"), "{report}");
        assert!(report.contains("halted=0"), "{report}");
    }
}
