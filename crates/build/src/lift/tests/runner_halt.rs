//! A guest function that halts has no result, so `FUNCTION` answers `ERROR` and not what was in
//! rax. Each call is judged by itself. `PSXRS_LIFT_PROBE` runs the real runner, with a guest that
//! halts in each way a thread can without ending the process, and then one that ends it.

use super::{Runner, request};

/// Every entry that halts has 0x77 in rax first: the value that used to be the result.
/// 1 returns what it is given; 2 to 6 halt: an instruction that cannot be lifted (`ud2` is one),
/// memory outside the guest's, a jump to what is not lifted, a return to somewhere else, and one
/// to another stack. 7 calls an import, and then returns; 8 calls it, and then halts. 9 reads
/// memory that is not mapped.
const GUEST: &str = r#"#include "psxrs_cpu.h"
static void import(Cpu*c,uint32_t x){uint64_t top=c->gpr[4];c->gpr[4]-=0x100;
  lx_store(c,c->gpr[4],8,0x400010ull);lx_host_import(c,x);c->gpr[4]=top;}
void lx_dynamic_dispatch(Cpu*c);
void lx_dispatch(Cpu*c){uint64_t which=c->rip>>16,given=c->gpr[7];
  if(c->rip==0x400000ull){import(c,0);lx_import_return(c);return;}
  c->gpr[0]=0x77;
  switch(which){
  case 0x101:c->gpr[0]=given;break;
  case 0x102:lx_unsupported(c,c->rip,4);return;
  case 0x103:(void)lx_load(c,c->memory_size+8,8);if(c->halted)return;break;
  case 0x104:c->rip=c->stack_base+0x100;lx_dynamic_dispatch(c);return;
  case 0x105:c->rip=0x1234;c->gpr[4]+=0x10;return;
  case 0x106:c->rip=0x1234;c->gpr[4]=0x1000;return;
  case 0x107:import(c,1);if(c->halted)return;c->gpr[0]=given;break;
  case 0x108:import(c,1);if(c->halted)return;c->gpr[0]=0x77;lx_unsupported(c,c->rip,4);return;
  case 0x109:c->gpr[0]=lx_load(c,0x3ffffff000ull,8);break;
  default:lx_unsupported(c,c->rip,6);return;}
  lx_import_return(c);}
"#;
const HALTS: [(u64, &str); 5] = [
    (0x102_0000, "class=4"),
    (0x103_0000, "class=5"),
    (0x104_0000, "class=6"),
    (0x105_0000, "class=8"),
    (0x106_0000, "class=9"),
];
const KEYS: &str = " CALL 4294967295 0 ";

fn start(name: &str) -> (Runner, String) {
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).expect("source");
    let runner = Runner::start_source(name, &source, GUEST, &[]);
    let main = runner.line();
    assert!(main.contains(" CALL 0 "), "{main}");
    (runner, request(&main))
}

/// Calls the function at `entry` as request `id`, which is in hex.
fn call(runner: &mut Runner, id: u64, entry: u64, given: u64) {
    runner.say(&format!("REQ {id:x} 1 FUNCTION {entry:x} {given:x} 0 0 0"));
}

/// The next answer. A thread that did not halt first asks for its destructors, and has none.
fn answer(runner: &mut Runner) -> String {
    loop {
        let line = runner.line();
        if !line.contains(KEYS) {
            return line;
        }
        runner.say(&format!("RES {} RETURN I 0", request(&line)));
    }
}

fn returns(runner: &mut Runner, id: u64, given: u64) {
    call(runner, id, 0x101_0000, given);
    assert_eq!(answer(runner), format!("RES {id:x} CALL 0 {given:x}"));
}

fn finish(mut runner: Runner, main: &str) {
    runner.say(&format!("RES {main} RETURN I 0"));
    let done = answer(&mut runner);
    assert!(done.starts_with("DONE 0 "), "{done}");
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
}

#[test]
fn a_function_that_halts_has_no_result_and_does_not_fail_another_call() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, main) = start("runner-halt");
    returns(&mut runner, 0x10, 5);
    for (index, (entry, class)) in (0u64..).zip(HALTS) {
        call(&mut runner, 0x20 + index, entry, 1);
        let line = answer(&mut runner);
        assert_eq!(line, format!("RES {:x} ERROR", 0x20 + index), "{class}");
        // its reason is on stderr, and the next call is not affected
        returns(&mut runner, 0x40 + index, 100 + index);
        let errors = runner.errors();
        let halted = errors
            .lines()
            .filter(|line| line.starts_with("lift thread halted thread=") && line.contains(class));
        assert_eq!(halted.count(), 1, "{class}: {errors}");
    }

    // a call that halts inside another, which waits in an import, fails only itself
    call(&mut runner, 0x60, 0x107_0000, 9);
    let outer = runner.line();
    assert!(outer.contains(" CALL 1 "), "{outer}");
    call(&mut runner, 0x61, HALTS[0].0, 1);
    assert_eq!(answer(&mut runner), "RES 61 ERROR");
    returns(&mut runner, 0x62, 11);
    runner.say(&format!("RES {} RETURN I 0", request(&outer)));
    assert_eq!(answer(&mut runner), "RES 60 CALL 0 9");

    // and a call that halts after one inside it that did not
    call(&mut runner, 0x63, 0x108_0000, 9);
    let outer = runner.line();
    returns(&mut runner, 0x64, 12);
    runner.say(&format!("RES {} RETURN I 0", request(&outer)));
    assert_eq!(answer(&mut runner), "RES 63 ERROR");
    finish(runner, &main);
}

#[test]
fn calls_on_two_threads_at_once_are_judged_apart() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, main) = start("runner-halt-two");
    // both are in their import before either goes on
    call(&mut runner, 0x70, 0x107_0000, 21);
    let good = runner.line();
    call(&mut runner, 0x71, 0x108_0000, 22);
    let bad = runner.line();
    assert!(good.contains(" CALL 1 ") && bad.contains(" CALL 1 "));
    runner.say(&format!("RES {} RETURN I 0", request(&bad)));
    assert_eq!(answer(&mut runner), "RES 71 ERROR");
    runner.say(&format!("RES {} RETURN I 0", request(&good)));
    assert_eq!(answer(&mut runner), "RES 70 CALL 0 15");
    finish(runner, &main);
}

/// `INVOKE` (a once function) answers the same way, call by call.
#[test]
fn an_invoked_function_that_halts_has_no_result_either() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, main) = start("runner-halt-invoke");
    for (index, (entry, _)) in (0u64..).zip(HALTS) {
        runner.say(&format!("REQ {:x} 1 INVOKE {entry:x} 1", 0xa0 + index));
        assert_eq!(answer(&mut runner), format!("RES {:x} ERROR", 0xa0 + index));
        runner.say(&format!("REQ {:x} 1 INVOKE 1010000 9", 0xb0 + index));
        assert_eq!(
            answer(&mut runner),
            format!("RES {:x} CALL 0 9", 0xb0 + index)
        );
    }
    finish(runner, &main);
}

/// The hook runs after the function came back, so it has a result whatever the hook does.
#[test]
fn a_halt_in_the_thread_exit_hook_does_not_take_the_result_away() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, main) = start("runner-halt-hook");
    runner.say(&format!("REQ 80 1 DTORS {:x}", HALTS[0].0));
    assert_eq!(answer(&mut runner), "RES 80 CALL 0 0");
    returns(&mut runner, 0x81, 31);
    assert!(
        !runner.errors().contains("lift thread halted"),
        "the function came back"
    );
    finish(runner, &main);
}

/// Unmapped memory inside the guest's range is an access violation, which ends the process.
#[test]
fn an_access_violation_ends_the_process_without_an_answer() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, _) = start("runner-halt-fault");
    call(&mut runner, 0x90, 0x109_0000, 1);
    let code = runner.exit_code().map(i32::cast_unsigned);
    assert_eq!(code, Some(0xc000_0005), "{}", runner.errors());
    assert!(
        runner.errors().contains("guest=3ffffff000"),
        "{}",
        runner.errors()
    );
}
