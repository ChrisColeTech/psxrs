#![allow(clippy::expect_used)]
//! The emitted header's gfx-address path, compiled by Apple clang and run: a tagged store and
//! load go through the run's resolver and the low 40-bit CPU address; a tagged address the
//! resolver refuses stops the guest with class 13 and a name, not by dereferencing the tag.

use std::process::Command;

const HARNESS: &str = r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
#include "psxrs_cpu.h"
static uint8_t memory[0x4000];
static int asked,allowed,writes;
static uint64_t resolve(uint64_t a,uint32_t n,int w){
 (void)n;asked++;if(a==0x100){allowed++;writes+=w;return 1;}return 0;}
int main(void){
 Cpu c;memset(&c,0,sizeof c);
 c.memory_base=(uint64_t)(uintptr_t)memory;c.memory_size=sizeof memory;
 c.stack_base=0x200;c.stack_size=0x100;c.gfx_resolve=resolve;
 lx_store(&c,LX_GFX_TAG+0x100,8,0x1122334455667788ull);
 uint64_t v=lx_load(&c,LX_GFX_TAG+0x100,8);
 unsigned char*bytes=memory+0x100;uint64_t raw=0;memcpy(&raw,bytes,8);
 printf("store %d load %llx raw %llx asked %d allowed %d writes %d\n",v==raw,v,
  (unsigned long long)raw,asked,allowed,writes);
 lx_load(&c,LX_GFX_TAG+0x200,8);
 printf("refused halted %d class %u at %llx\n",c.halted,c.unsupported_class,
  (unsigned long long)c.unsupported_address);
 return 0;}
"#;

fn run() -> Option<String> {
    let found = Command::new("xcrun")
        .args(["--find", "clang"])
        .output()
        .ok()?;
    if !found.status.success() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("psxrs-gfx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch folder");
    std::fs::write(dir.join("psxrs_cpu.h"), translator::runtime_header()).expect("header");
    let source = dir.join("harness.c");
    let program = dir.join("harness");
    std::fs::write(&source, HARNESS).expect("harness source");
    let compiled = Command::new("xcrun")
        .args([
            "clang",
            "-std=c11",
            "-Wall",
            "-Wno-misleading-indentation",
            "-I",
        ])
        .arg(&dir)
        .arg("-o")
        .arg(&program)
        .arg(&source)
        .status()
        .expect("xcrun clang");
    assert!(compiled.success(), "the gfx path compiles");
    let output = Command::new(&program).output().expect("the harness runs");
    std::fs::remove_dir_all(&dir).expect("remove the scratch folder");
    assert!(output.status.success());
    Some(String::from_utf8(output.stdout).expect("text"))
}

#[test]
fn a_tagged_access_resolves_or_stops_by_name() {
    let Some(out) = run() else {
        return;
    };
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        "store 1 load 1122334455667788 raw 1122334455667788 asked 2 allowed 2 writes 1"
    );
    assert_eq!(lines[1], "refused halted 1 class 13 at 20000000200");
}

/// The assembled macOS runner still compiles with the host's `resolve_gfx` field and the
/// `Cpu.gfx_resolve` initialisation; this is the C the game build compiles, not the header
/// alone.
#[test]
fn the_macos_runner_compiles_with_the_gfx_hook() {
    let json = serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS4", "title": "t", "title_id": "TEST00003",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": 0x40_0000,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    let manifest: relinker::NativeManifest = serde_json::from_value(json).expect("manifest");
    let source = super::runner_macos::source(&manifest, 0x40_0000).expect("runner source");
    let dir = std::env::temp_dir().join(format!("psxrs-runner-gfx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch folder");
    std::fs::write(dir.join("psxrs_cpu.h"), translator::runtime_header()).expect("header");
    let file = dir.join("runner.c");
    std::fs::write(&file, source).expect("runner source");
    let compiled = Command::new("xcrun")
        .args([
            "clang",
            "-std=c11",
            "-Wno-misleading-indentation",
            "-fsyntax-only",
            "-I",
        ])
        .arg(&dir)
        .arg(&file)
        .status()
        .expect("xcrun clang");
    std::fs::remove_dir_all(&dir).expect("remove the scratch folder");
    assert!(compiled.success(), "the assembled macOS runner compiles");
}
