#![allow(clippy::expect_used)]
//! The macOS runner's `lx_tsc`/`lx_tsc_aux`/`lx_cpuid` (`runner_macos_c::CPU`), compiled by Apple
//! clang inside a harness that stands in for the runner's thread context, and run: the four
//! leaves First Light reads answer the PS4's processor, any other leaf answers zero and halts the
//! calling guest thread by name (class 12), and the counter is the Mach clock `os` reads.

use std::process::Command;

const HARNESS: &str = r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
typedef struct{uint64_t rip,unsupported_address;uint32_t unsupported_class;int halted;}Cpu;
typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;
static Cpu cpu={.rip=0x140001000ull};static ThreadContext context={1,&cpu};
static ThreadContext*thread_context(void){return &context;}
static uint64_t current_thread_id(void){return context.id;}
@CPU@
static void leaf(uint32_t n){uint32_t r[4];lx_cpuid(n,0,r);
 printf("%x %08x %08x %08x %08x\n",n,r[0],r[1],r[2],r[3]);}
int main(void){
 leaf(0);leaf(1);leaf(0x80000000u);leaf(0x80000006u);
 uint32_t r[4]={1,1,1,1};lx_cpuid(1,7,r);printf("subleaf %08x\n",r[0]);
 printf("halted %d\n",cpu.halted);
 lx_cpuid(7,0,r);printf("7 %x %x %x %x halted %d class %u at %llx\n",r[0],r[1],r[2],r[3],
  cpu.halted,cpu.unsupported_class,(unsigned long long)cpu.unsupported_address);
 uint64_t a=lx_tsc(),b=mach_absolute_time(),c=lx_tsc();
 printf("clock %d aux %llu\n",a<=b&&b<=c&&a<c+1,(unsigned long long)lx_tsc_aux());
 return 0;}
"#;

/// The C's stdout and stderr; `None` without Apple clang.
fn run() -> Option<(String, String)> {
    let found = Command::new("xcrun")
        .args(["--find", "clang"])
        .output()
        .ok()?;
    if !found.status.success() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("psxrs-runner-cpu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let source = dir.join("cpu.c");
    let program = dir.join("cpu");
    let text = HARNESS.replace("@CPU@", crate::lift::runner_macos_c::CPU);
    std::fs::write(&source, text).expect("harness source");
    let compiled = Command::new("xcrun")
        .args(["clang", "-std=c11", "-Wall", "-Werror", "-o"])
        .args([&program, &source])
        .status()
        .expect("xcrun clang");
    assert!(compiled.success(), "the runner's CPU text compiles");
    let output = Command::new(&program).output().expect("the harness runs");
    std::fs::remove_dir_all(&dir).expect("remove the scratch folder");
    assert!(output.status.success());
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("text");
    Some((text(output.stdout), text(output.stderr)))
}

#[test]
fn the_runner_answers_first_lights_leaves_and_stops_on_any_other() {
    let Some((out, err)) = run() else {
        return;
    };
    let lines: Vec<&str> = out.lines().collect();
    let words = |line: &str| -> Vec<u32> {
        let hex = line.split(' ').skip(1).take(4);
        hex.map(|word| u32::from_str_radix(word, 16).expect("hex"))
            .collect()
    };
    // leaf 0: the highest standard leaf, and "AuthenticAMD" in ebx, edx, ecx
    let zero = words(lines[0]);
    let vendor: Vec<u8> = [zero[1], zero[3], zero[2]]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    assert_eq!(
        (zero[0], vendor.as_slice()),
        (0xd, b"AuthenticAMD".as_slice())
    );
    // leaf 1: family 16h (0xf + extended 7), model 0; SSE, SSE2, SSE3, SSSE3, which First Light tests
    let one = words(lines[1]);
    assert_eq!(((one[0] >> 8) & 0xf) + ((one[0] >> 20) & 0xff), 0x16);
    assert_eq!(one[3] & (3 << 25), 3 << 25);
    assert_eq!(one[2] & ((1 << 9) | 1), (1 << 9) | 1);
    // the extended leaves reach 0x80000006, which gives 64-byte lines and a 2048 KiB L2
    let extended = words(lines[2]);
    assert!(extended[0] >= 0x8000_0006);
    let cache = words(lines[3]);
    assert_eq!((cache[2] & 0xff, cache[2] >> 16), (64, 2048));
    // a leaf's subleaf changes nothing for these leaves, and none of them halts
    assert_eq!(lines[4], format!("subleaf {:08x}", one[0]));
    assert_eq!(lines[5], "halted 0");
    assert_eq!(lines[6], "7 0 0 0 0 halted 1 class 12 at 140001000");
    let stop = "lift cpuid stopped: leaf 0x7 subleaf 0 is not in the console's table thread=1";
    assert_eq!(err.trim_end(), stop);
    assert_eq!(lines[7], "clock 1 aux 0");
}
