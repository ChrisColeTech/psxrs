#![allow(clippy::unwrap_used)]

//! A title's hook at a guest instruction (`emit_hook.rs`), compiled and run with Apple clang: the
//! host sees the registers as they are before the instruction, its changes reach the guest, and
//! its answer picks the resume address or the instruction. Where Apple clang is not installed,
//! the emitted text alone is checked.
//!   0x1000 mov eax,1; 0x1005 mov ebx,2 (hooked, resume 0x100f); 0x100a mov eax,3;
//!   0x100f add eax,ebx; 0x1011 ret

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, Hook, decode_function, emit_chunks, runtime_header};

const CODE: [u8; 18] = [
    0xb8, 1, 0, 0, 0, 0xbb, 2, 0, 0, 0, 0xb8, 3, 0, 0, 0, 0x01, 0xd8, 0xc3,
];

fn emitted() -> String {
    let function = decode_function("hooked", &CODE, 0x1000, 0x1012).unwrap();
    let hook = Hook {
        id: 7,
        resume: Some(0x100f),
    };
    let options = EmitOptions {
        hooks: BTreeMap::from([(0x1005, hook)]),
        ..EmitOptions::default()
    };
    emit_chunks(&[function], &options).unwrap().remove(0).c
}

#[test]
fn a_hook_is_called_before_its_instruction_and_may_jump_to_its_resume() {
    let c = emitted();
    assert_eq!(c.matches("lx_hook(c,7)").count(), 1);
    assert!(c.contains("L_100f:"), "the resume is a label");
    let hook = c.find("lx_hook(c,7)").unwrap();
    let instruction = c.find("0x2ull").unwrap();
    assert!(hook < instruction, "the hook comes before mov ebx,2");
    let plain = decode_function("plain", &CODE, 0x1000, 0x1012).unwrap();
    let plain = emit_chunks(&[plain], &EmitOptions::default()).unwrap();
    assert!(!plain[0].c.contains("lx_hook"));
}

#[test]
fn a_hook_s_answer_and_registers_reach_the_guest() {
    let Ok(version) = Command::new("xcrun").args(["clang", "--version"]).output() else {
        return;
    };
    if !version.status.success() {
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/title-hooks");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(folder.join("chunk.c"), emitted()).unwrap();
    std::fs::write(folder.join("harness.c"), HARNESS).unwrap();
    let compile = Command::new("xcrun")
        .current_dir(&folder)
        .args([
            "clang",
            "-std=c11",
            "-O2",
            "chunk.c",
            "harness.c",
            "-o",
            "hooks",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&compile.stderr);
    assert!(compile.status.success(), "{stderr}");
    let run = Command::new(folder.join("hooks")).output().unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{stdout}");
    // Answered 1: rbx is the hook's 40 and the two moves are skipped, 1 + 40.
    assert!(stdout.contains("resumed seen_rax=1 rax=41"), "{stdout}");
    // Answered 0: the instruction runs and overwrites the hook's rbx, 3 + 2.
    assert!(stdout.contains("declined seen_rax=1 rax=5"), "{stdout}");
}

const HARNESS: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
static int answer; static uint64_t seen_rax;
int lx_hook(Cpu *c, uint32_t id) {
  if (id != 7) return 0;
  seen_rax = c->gpr[0]; c->gpr[3] = 40; return answer;
}
void lx_dispatch(Cpu *c) { lx_unsupported(c, c->rip, 6); }
void lx_host_import(Cpu *c, uint32_t index) { (void)index; lx_unsupported(c, c->rip, 6); }
void lx_trace_instruction(Cpu *c, uint64_t rip, uint64_t flags, uint64_t r0, uint64_t r1,
  uint64_t r2, uint64_t r3, uint64_t r4, uint64_t r5, uint64_t r6, uint64_t r7) {
  (void)c; (void)rip; (void)flags; (void)r0; (void)r1; (void)r2; (void)r3; (void)r4; (void)r5;
  (void)r6; (void)r7; }
int lx_return(Cpu *c, uint64_t slot, uint64_t back, uint64_t site) {
  (void)slot; (void)back; lx_unsupported(c, site, 8); return 1;
}
static void run(const char *name) {
  static uint8_t memory[0x200]; Cpu c = {0}; uint64_t back = 0xdead;
  memcpy(memory + 0x100, &back, 8); c.memory_base = (uint64_t)(uintptr_t)memory;
  c.memory_size = sizeof(memory); c.gpr[4] = 0x100; c.rflags = 2;
  f_1000(&c);
  printf("%s seen_rax=%llx rax=%llu halted=%d\n", name, (unsigned long long)seen_rax,
         (unsigned long long)c.gpr[0], c.halted);
}
int main(void) { answer = 1; run("resumed"); answer = 0; run("declined"); return 0; }
"#;
