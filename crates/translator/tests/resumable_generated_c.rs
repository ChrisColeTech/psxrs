use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function_in_image, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[test]
fn lifted_frames_resume_after_explicit_guest_throw_transfer() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/l3-resumable");
    std::fs::create_dir_all(&output).unwrap();
    let functions = fixture().unwrap();
    let options = EmitOptions {
        resumable_functions: BTreeSet::from([0x1000]),
        ..EmitOptions::default()
    };
    let chunks = emit_chunks(&functions, &options).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), &chunks[0].c).unwrap();
    std::fs::write(output.join("harness.c"), harness()).unwrap();
    let executable = output.join("fixture.exe");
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
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("guest_unwind=explicit"));
}

fn fixture() -> Result<Vec<translator::DecodedFunction>, translator::TranslateError> {
    let mut image = vec![0x90; 0x16];
    image[..11].copy_from_slice(&[0xe8, 0x0b, 0, 0, 0, 0xb8, 42, 0, 0, 0, 0xc3]);
    image[0x10..].copy_from_slice(&[0xe8, 0xeb, 0x1f, 0, 0, 0xc3]);
    [("caller", 0x1000, 0x100b), ("callee", 0x1010, 0x1016)]
        .into_iter()
        .map(|(name, start, end)| decode_function_in_image(name, &image, 0x1000, start, end))
        .collect()
}

fn harness() -> &'static str {
    r#"#include "psxrs_cpu.h"
#include <stdio.h>
void f_1000(Cpu *c);
void lx_dispatch(Cpu *c) {
  if(c->rip!=0x3000ull){lx_unsupported(c,c->rip,6);return;}
  c->gpr[0]=0xfeed;c->gpr[2]=7;c->gpr[4]=0x100;c->rflags=2;
  c->resume_owner=0x1000;c->resume_pc=0x1005;c->unwind_status=2;
}
int main(void) {
  uint8_t memory[0x200]={0};Cpu c={0};uint64_t outer=0xdead;
  memcpy(memory+0x100,&outer,8);c.memory_base=(uint64_t)(uintptr_t)memory;
  c.memory_size=sizeof(memory);c.gpr[4]=0x100;c.rflags=2;f_1000(&c);
  uint64_t caller=0,callee=0;memcpy(&caller,memory+0xf8,8);memcpy(&callee,memory+0xf0,8);
  if(c.gpr[0]!=42||c.gpr[2]!=7||c.gpr[4]!=0x108||c.rip!=0xdead||c.unwind_status!=2)return 1;
  if(caller!=0x1005||callee!=0x1015||c.resume_owner||c.resume_pc)return 2;
  puts("guest_unwind=explicit");puts("host_unwind=not_used");
  puts("guest_return_addresses=retained");return 0;
}
"#
}
