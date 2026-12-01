//! Every thread that runs lifted code does its x87 arithmetic at 64-bit precision: Windows starts
//! every thread but main with a host control word of 0x27f, which rounds to 53 bits.
//! `PSXRS_LIFT_PROBE` compiles the real runner, and the guest uses the lifted x87 helpers.

use super::{Runner, request};

const INITIALIZER: u64 = 0x60_0000;
/// Every check passed, and the host's control word, above the checks, was 0x37f.
const RIGHT: u64 = 0x3_7f0f;

/// The checks, from bit 0: the host's word is 0x37f; `1 + 2^-59` is not 1; 1/3 rounded down and
/// rounded up are one unit of 64-bit precision apart; the host's word is the same afterwards.
/// Every thread checks before an import and after it, and main calls another with the results.
const GUEST: &str = r#"#include "psxrs_cpu.h"
static uint64_t early;
static uint64_t word(void){uint16_t w;__asm__ volatile("fnstcw %0":"=m"(w));return w;}
static uint64_t check(Cpu*c){uint64_t host=word(),ok=host==0x37f;uint16_t control=c->x87.control;
  ok|=(uint64_t)(lx_x87_calc(c,LX_XADD,1,0x1p-59L)!=1)<<1;
  c->x87.control=0x77f;volatile long double down=lx_x87_calc(c,LX_XDIV,1,3);
  c->x87.control=0xb7f;volatile long double up=lx_x87_calc(c,LX_XDIV,1,3);
  c->x87.control=control;ok|=(uint64_t)(up-down==0x1p-65L)<<2;
  return ok|(uint64_t)(word()==host)<<3|host<<8;}
static void import(Cpu*c,unsigned x){c->gpr[4]-=8;lx_store(c,c->gpr[4],8,0x400010ull);lx_host_import(c,x);}
void lx_dispatch(Cpu*c){
  if(c->rip==0x600000ull){early=check(c);lx_import_return(c);return;}
  int main_thread=c->rip==0x400000ull;uint64_t top=c->gpr[4],before=check(c);
  c->gpr[4]-=0x100;import(c,0);if(c->halted)return;uint64_t both=before|check(c)<<32;
  if(main_thread){c->gpr[7]=early;c->gpr[6]=both;import(c,1);}
  c->gpr[0]=both;c->gpr[4]=top;lx_import_return(c);}
"#;

/// What a thread started by `start` returns. Its import, its destructors and the answer to its
/// start can come in any order.
pub(super) fn returned(runner: &mut Runner, start: &str) -> u64 {
    runner.say(&format!("REQ 77 1 {start}"));
    let spawned = start.starts_with("SPAWN");
    let (mut id, mut finished, mut joined) = (None, false, false);
    loop {
        let line = runner.line();
        if let Some(answer) = line.strip_prefix("RES 77 CALL ") {
            let words: Vec<_> = answer.split(' ').collect();
            if !spawned || joined {
                return u64::from_str_radix(words[1], 16).expect("value");
            }
            id = Some(words[0].to_owned());
        } else {
            finished |= line.contains(" CALL 4294967295 0 ");
            runner.say(&format!("RES {} RETURN I 0", request(&line)));
        }
        if let (Some(id), true, false) = (&id, finished, joined) {
            runner.say(&format!("REQ 77 1 JOIN {id}"));
            joined = true;
        }
    }
}

#[test]
fn every_guest_thread_works_at_64_bit_x87_precision() {
    let source = super::super::source(&super::super::manifest(&[INITIALIZER]), 0x40_0000);
    let source = source.expect("source");
    assert_eq!(source.matches("fldcw").count(), 1);
    assert!(source.contains("static void cpu_start(Cpu*c){uint16_t host=0x37f;__asm__"));
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let mut runner = Runner::start_source("runner-precision", &source, GUEST, &[]);
    let first = runner.line();
    assert!(first.contains(" CALL 0 400010 "), "{first}");
    runner.say(&format!("RES {} RETURN I 0", request(&first)));
    let main = runner.line();
    let words: Vec<_> = main.split(' ').collect();
    let read = |text: &str| u64::from_str_radix(text, 16).expect("checks");
    let both = read(words[7]);
    let mut checks = vec![
        ("initializer", read(words[6])),
        ("main", both & 0xffff_ffff),
        ("main after an import", both >> 32),
    ];
    for (name, after, start) in [
        ("spawned", "spawned after", "SPAWN 500000 0 10000 0 0"),
        ("invoked", "invoked after", "INVOKE 500000 0"),
        ("called", "called after", "FUNCTION 500000 0 0 0 0"),
    ] {
        let both = returned(&mut runner, start);
        checks.push((name, both & 0xffff_ffff));
        checks.push((after, both >> 32));
    }
    runner.say(&format!("RES {} RETURN I 0", request(&main)));
    assert!(runner.line().starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
    println!("{checks:x?}");
    let wrong: Vec<_> = checks.iter().filter(|check| check.1 != RIGHT).collect();
    assert!(wrong.is_empty(), "not {RIGHT:x}: {wrong:x?}");
}
