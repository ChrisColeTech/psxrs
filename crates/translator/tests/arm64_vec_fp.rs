#![allow(clippy::unwrap_used)]

//! The portable vector FP lane's MXCSR flags on arm64 (`c_simd.rs` `lx_vec_fp`), compiled and
//! run with Apple clang: it writes the host's rounding mode and flags only when it must, and the
//! flags it adds are still exactly the operation's. Runs only where Apple clang is installed.
//!
//! Compiled with `-ffp-model=strict`: without it (the image's `-O3 -ffp-contract=off`) clang may
//! move the arithmetic across the flag reads, and the divide by zero below raises no flag at
//! all, with this lane's code before this change as after it (recorded in M7.md §26.7).

use std::path::Path;
use std::process::Command;

use translator::runtime_header;

fn apple_clang_present() -> bool {
    let Ok(version) = Command::new("xcrun").args(["clang", "--version"]).output() else {
        return false;
    };
    version.status.success() && String::from_utf8_lossy(&version.stdout).contains("Apple")
}

#[test]
fn the_portable_lane_adds_exactly_the_operation_s_flags() {
    if !apple_clang_present() || !cfg!(target_arch = "aarch64") {
        println!("arm64_vec_fp: Apple clang on arm64 not found; skipped");
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("target/arm64-vec-fp");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(folder.join("check.c"), CHECK).unwrap();
    let compile = Command::new("xcrun")
        .current_dir(&folder)
        .args([
            "clang",
            "-std=c11",
            "-O2",
            "-ffp-model=strict",
            "check.c",
            "-o",
            "check",
        ])
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(folder.join("check")).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stdout)
    );
}

/// Each case returns its own code: a flag missed, a stale host flag leaked, a mode not honoured.
const CHECK: &str = r#"#include "psxrs_cpu.h"
#include <stdio.h>
static void put(Cpu*c,int r,float v){memcpy(c->ymm[r].bytes,&v,4);}
static float get(Cpu*c,int r){float v;memcpy(&v,c->ymm[r].bytes,4);return v;}
static void divide(Cpu*c,float a,float b){put(c,1,a);put(c,2,b);
  lx_vec_fp(c,LX_VDIV,0,1,0,2,0,16,4,1,0);}
int main(void){static Cpu c;
  c.mxcsr=0x1f80;divide(&c,1,0);if((c.mxcsr&0x3f)!=4){printf("zero %x\n",c.mxcsr);return 1;}
  c.mxcsr=0x1f80;divide(&c,1,2);if(c.mxcsr&0x3f){printf("exact %x\n",c.mxcsr);return 2;}
  /* A host flag MXCSR lacks must not reach the guest. */
  volatile float zero=0;volatile float nan=zero/zero;(void)nan;
  c.mxcsr=0x1f80;divide(&c,1,4);if(c.mxcsr&0x3f){printf("stale %x\n",c.mxcsr);return 3;}
  /* A flag MXCSR has stays, and a new one is added beside it. */
  c.mxcsr=0x1f80|32;divide(&c,1,0);if((c.mxcsr&0x3f)!=(32|4)){printf("both %x\n",c.mxcsr);return 4;}
  /* Inexact again after it was cleared from MXCSR, while the hardware may still hold it. */
  c.mxcsr=0x1f80;divide(&c,1,3);if((c.mxcsr&0x3f)!=32){printf("again %x\n",c.mxcsr);return 5;}
  c.mxcsr=0x1f80;divide(&c,1,3);if((c.mxcsr&0x3f)!=32){printf("twice %x\n",c.mxcsr);return 6;}
  /* Round down, then the host's mode is back to nearest. */
  c.mxcsr=0x1f80|(1<<13);divide(&c,1,3);float down=get(&c,0);
  c.mxcsr=0x1f80|(2<<13);divide(&c,1,3);float up=get(&c,0);
  if(!(down<up)){printf("modes %a %a\n",down,up);return 7;}
  if(fegetround()!=FE_TONEAREST){printf("host mode %d\n",fegetround());return 8;}
  return 0;}
"#;
