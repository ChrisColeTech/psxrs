#![allow(clippy::unwrap_used)]

//! The portability proof for the emitted C (M1a, docs/13 §2.2): Apple clang compiles the header,
//! the package runtime and a caller to arm64 objects with `-Werror`. A `-c` compile exercises the
//! inline-asm and atomic bodies, which `-fsyntax-only` would skip (docs/13 §0.1 item 1). The test
//! runs only where Apple clang is installed (`xcrun`); elsewhere it is a no-op.

use std::path::Path;
use std::process::Command;

use translator::{package_header, package_runtime, runtime_header};

/// `xcrun clang` supplies the SDK, which a bare `-target` compile needs for its system headers.
const FLAGS: [&str; 4] = ["-target", "arm64-apple-macos", "-std=c11", "-Werror"];

fn apple_clang_present() -> bool {
    let Ok(version) = Command::new("xcrun").args(["clang", "--version"]).output() else {
        return false;
    };
    version.status.success() && String::from_utf8_lossy(&version.stdout).contains("Apple")
}

fn compile(folder: &Path, source: &str) -> std::process::Output {
    Command::new("xcrun")
        .current_dir(folder)
        .arg("clang")
        .args(FLAGS)
        .args(["-c", source, "-o"])
        .arg(folder.join(format!("{source}.o")))
        .output()
        .unwrap()
}

#[test]
fn the_emitted_header_and_runtime_compile_for_arm64() {
    if !apple_clang_present() {
        println!("arm64_compile: Apple clang not found; skipped");
        return;
    }
    let standalone = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("target/arm64-compile/standalone");
    std::fs::create_dir_all(&standalone).unwrap();
    std::fs::write(standalone.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(standalone.join("caller.c"), CALLER).unwrap();
    let caller = compile(&standalone, "caller.c");
    assert!(
        caller.status.success(),
        "standalone header:\n{}",
        String::from_utf8_lossy(&caller.stderr)
    );

    // A package compiles two files: the header with out-of-line prototypes, and the runtime with
    // their bodies (`#include "psxrs_cpu.h"`), what every link builds (c_runtime.rs).
    let package = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("target/arm64-compile/package");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(package.join("psxrs_cpu.h"), package_header().unwrap()).unwrap();
    std::fs::write(package.join("psxrs_runtime.c"), package_runtime().unwrap()).unwrap();
    let runtime = compile(&package, "psxrs_runtime.c");
    assert!(
        runtime.status.success(),
        "package runtime:\n{}",
        String::from_utf8_lossy(&runtime.stderr)
    );
}

/// A caller that exercises every fix M1a makes to the arm64 path: the runner's clock and id, the
/// cpuid table, the 16-byte compare-exchange (CASP), and the segment-selector reader. Compiled, not
/// run.
const CALLER: &str = r#"#include "psxrs_cpu.h"
static uint64_t lx_probe_result;
void lx_arm64_probe(Cpu *c) {
  uint64_t t = lx_tsc();
  uint32_t leaves[4] = {0};
  lx_cpuid((uint32_t)t, (uint32_t)(t >> 32), leaves);
  uint64_t low = 0, high = 0;
  int same = lx_cas16(c, 0, &low, &high, 1, 2);
  lx_probe_result = t + lx_tsc_aux() + lx_segment_selector(1) + leaves[0] + low + high + (uint64_t)same;
}
"#;
