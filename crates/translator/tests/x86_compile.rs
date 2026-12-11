#![allow(clippy::unwrap_used)]

//! The x86 side of `arm64_compile.rs`: the developer llvm-mingw clang compiles the emitted header
//! and a caller of its x86-only helpers (`LX_NATIVE_X86`) to an x86-64 object. Those bodies are
//! skipped on an arm64 host, so a Mac-side change to them is only ever compiled here. The test
//! runs only where that clang is installed; elsewhere it is a no-op.

use std::path::{Path, PathBuf};
use std::process::Command;

use translator::runtime_header;

const FLAGS: [&str; 4] = ["-target", "x86_64-w64-mingw32", "-std=c11", "-Werror"];

fn mingw_clang() -> Option<PathBuf> {
    let clang = Path::new(r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe");
    clang.is_file().then(|| clang.to_path_buf())
}

#[test]
fn the_emitted_header_compiles_for_x86_64() {
    let Some(clang) = mingw_clang() else {
        println!("x86_compile: llvm-mingw clang not found; skipped");
        return;
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("target/x86-compile/standalone");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(folder.join("caller.c"), CALLER).unwrap();
    let output = Command::new(clang)
        .current_dir(&folder)
        .args(FLAGS)
        .args(["-c", "caller.c", "-o", "caller.o"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "standalone header:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A caller of the helpers only an x86 host compiles: the counter, its id, the cpuid table and the
/// segment-selector reader. Compiled, not run.
const CALLER: &str = r#"#include "psxrs_cpu.h"
static uint64_t lx_probe_result;
void lx_x86_probe(void) {
  uint64_t t = lx_tsc();
  uint32_t leaves[4] = {0};
  lx_cpuid((uint32_t)t, (uint32_t)(t >> 32), leaves);
  lx_probe_result = t + lx_tsc_aux() + lx_segment_selector(1) + leaves[0];
}
"#;
