#![allow(clippy::unwrap_used)]

//! The portable vector FP lane's MXCSR flags on arm64 (`c_simd.rs` `lx_vec_fp`, `c_mxcsr.rs`),
//! compiled and run with Apple clang at the image's flags: the flags stay in FPSR between a
//! load and a fold, as x86's stay in the hardware MXCSR, and what a fold adds is exactly the
//! operations' since the load. The lane writes the rounding mode only around a guest mode
//! that is not nearest. Runs only where Apple clang is installed.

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
    std::fs::write(folder.join("cases.c"), include_str!("arm64_vec_cases.c")).unwrap();
    let compile = Command::new("xcrun")
        .current_dir(&folder)
        .args([
            "clang",
            "-std=c11",
            "-O3",
            "-ffp-contract=off",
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
#include "cases.c"
static void put(Cpu*c,int r,float v){memcpy(c->ymm[r].bytes,&v,4);}
static float get(Cpu*c,int r){float v;memcpy(&v,c->ymm[r].bytes,4);return v;}
/* As the runner runs guest code: a load on the way in, a fold on the way out. */
static void divide(Cpu*c,float a,float b){put(c,1,a);put(c,2,b);lx_mxcsr_load(c);
  lx_div_ss(c,0,1,0,2,0,0);lx_mxcsr_fold(c);}
int main(void){static Cpu c;
  c.mxcsr=0x1f80;divide(&c,1,0);if((c.mxcsr&0x3f)!=4){printf("zero %x\n",c.mxcsr);return 1;}
  c.mxcsr=0x1f80;divide(&c,1,2);if(c.mxcsr&0x3f){printf("exact %x\n",c.mxcsr);return 2;}
  /* A host flag raised before the load must not reach the guest. */
  volatile float zero=0;volatile float nan=zero/zero;(void)nan;
  c.mxcsr=0x1f80;divide(&c,1,4);if(c.mxcsr&0x3f){printf("stale %x\n",c.mxcsr);return 3;}
  /* A flag MXCSR has stays, and a new one is added beside it. */
  c.mxcsr=0x1f80|32;divide(&c,1,0);if((c.mxcsr&0x3f)!=(32|4)){printf("both %x\n",c.mxcsr);return 4;}
  /* Inexact again after it was cleared from MXCSR, and the fold of an exact one adds none. */
  c.mxcsr=0x1f80;divide(&c,1,3);if((c.mxcsr&0x3f)!=32){printf("again %x\n",c.mxcsr);return 5;}
  c.mxcsr=0x1f80;divide(&c,1,3);if((c.mxcsr&0x3f)!=32){printf("twice %x\n",c.mxcsr);return 6;}
  /* Round down, then the host's mode is back to nearest. */
  c.mxcsr=0x1f80|(1<<13);divide(&c,1,3);float down=get(&c,0);
  c.mxcsr=0x1f80|(2<<13);divide(&c,1,3);float up=get(&c,0);
  if(!(down<up)){printf("modes %a %a\n",down,up);return 7;}
  if(fegetround()!=FE_TONEAREST){printf("host mode %d\n",fegetround());return 8;}
  int scalar=check_scalar();if(scalar)return scalar;
  return check_packed();}
"#;
