//! Every guest thread starts with the x87 state of a real process: control word 0x37f, status 0,
//! and every register empty. `PSXRS_LIFT_PROBE` compiles the real runner. The guest reads the
//! state as a title can, through the lifted `fnstenv` and `fxsave`.

use super::{Runner, request};

/// A module's initializer, which runs on main before its entry.
const INITIALIZER: u64 = 0x60_0000;
/// The control word, then the status, the tag word and the tag byte of `fxsave`, 16 bits each.
const START: u64 = 0xffff_0000_037f;

/// The initializer reads the state. Main reads it again, sets its own control word to 0xc7f, and
/// calls import 0 with both. Every other thread returns what it reads.
const GUEST: &str = r#"#include "psxrs_cpu.h"
static uint64_t early;
static uint64_t state(Cpu*c){uint64_t at=(c->gpr[4]-0x400)&~15ull;lx_x87_env(c,at,0);lx_fxstate(c,at+0x40,0);
  return lx_load(c,at,2)|lx_load(c,at+4,2)<<16|lx_load(c,at+8,2)<<32|lx_load(c,at+0x44,1)<<48;}
void lx_dispatch(Cpu*c){
  if(c->rip==0x600000ull){early=state(c);lx_import_return(c);return;}
  if(c->rip!=0x400000ull){c->gpr[0]=state(c);c->x87.control=0xc7f;lx_import_return(c);return;}
  uint64_t top=c->gpr[4];c->gpr[7]=early;c->gpr[6]=state(c);c->x87.control=0xc7f;
  c->gpr[4]-=0x100;lx_store(c,c->gpr[4],8,0x400010ull);lx_host_import(c,0);
  c->gpr[4]=top;lx_import_return(c);}
"#;

#[test]
fn only_cpu_start_sets_a_threads_first_state() {
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).expect("source");
    assert_eq!(source.matches("cpu_start(").count(), 3);
    assert!(source.contains("int main(void){Cpu c;cpu_start(&c);"));
    assert!(source.contains("if(c)cpu_start(c);return c;}"));
    assert_eq!(source.matches("mxcsr=").count(), 1);
    assert!(!source.contains("Cpu c={0}"));
}

#[test]
fn every_kind_of_thread_starts_with_the_x87_state_of_a_real_process() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let source = super::super::source(&super::super::manifest(&[INITIALIZER]), 0x40_0000);
    let source = source.expect("source");
    let mut runner = Runner::start_source("runner-start", &source, GUEST, &[]);
    let main = runner.line();
    let words: Vec<_> = main.split(' ').collect();
    let read = |text: &str| u64::from_str_radix(text, 16).expect("state");
    // After the import's number and its caller: rdi, then rsi.
    let mut states = vec![("initializer", read(words[6])), ("main", read(words[7]))];
    // Main has changed its control word by now, and no thread it makes starts with that.
    for (name, start) in [
        ("spawned", "SPAWN 500000 0 10000 0 0"),
        ("invoked", "INVOKE 500000 0"),
        ("called", "FUNCTION 500000 0 0 0 0"),
    ] {
        runner.say(&format!("REQ 77 1 {start}"));
        let mut line = runner.line();
        let mut spawned = None;
        if let Some(answer) = line.strip_prefix("RES 77 CALL ") {
            spawned = answer.split(' ').next().map(str::to_owned);
            line = runner.line();
        }
        // A finishing thread asks for its destructors.
        assert!(line.contains(" CALL 4294967295 0 "), "{line}");
        runner.say(&format!("RES {} RETURN I 0", request(&line)));
        if let Some(id) = spawned {
            runner.say(&format!("REQ 77 1 JOIN {id}"));
        }
        let line = runner.line();
        let value = line.rsplit(' ').next().expect("value");
        assert!(line.starts_with("RES 77 CALL "), "{line}");
        states.push((name, read(value)));
    }
    runner.say(&format!("RES {} RETURN I 0", request(&main)));
    assert!(runner.line().starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
    println!("{states:x?}");
    let wrong: Vec<_> = states.iter().filter(|state| state.1 != START).collect();
    assert!(wrong.is_empty(), "not {START:x}: {wrong:x?}");
}
