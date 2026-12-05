//! Actual C runner against the Rust mapping: payload, callbacks, retirement and stop.
use super::{Runner, request};
use crate::constants::slots as words;
use crate::services::platform::{SlotRequest, Slots};
use std::sync::{Arc, mpsc};
use std::time::Duration;

const GUEST: &str = r#"#include "psxrs_cpu.h"
void lx_dispatch(Cpu*c){
  if(c->rip==0x700000){c->gpr[0]=lx_load(c,0x3ffffff000ull,8);return;}
  if(c->rip==0x800000){c->gpr[0]=(c->gpr[4]&15)==8?c->fs_base+c->gpr[7]+c->gpr[6]+c->gpr[2]+c->gpr[1]:0;
   c->gpr[3]=0xdead;c->fs_base=0;lx_import_return(c);return;}
  uint64_t top=c->gpr[4];uint32_t index=(c->rip==0x400000?0:c->rip==0x600000?2:1);
  c->gpr[4]-=0x100;lx_store(c,c->gpr[4],8,0x400010);
  unsigned r[]={7,6,2,1,8,9};for(int i=0;i<6;i++)c->gpr[r[i]]=0x100+i;
  for(int i=0;i<8;i++)for(int j=0;j<16;j++)c->ymm[i].bytes[j]=i*16+j;
  for(int i=0;i<4;i++)lx_store(c,c->gpr[4]+8+i*8,8,0x200+i);
  c->gpr[3]=0x5150;lx_host_import(c,index);if(index==2)memcpy(&c->gpr[0],c->ymm[0].bytes,8);
  if(!c->halted&&(c->gpr[3]!=0x5150||!c->fs_base))c->gpr[0]=lx_load(c,0x3ffffff000ull,8);
  c->gpr[4]=top;if(!c->halted)lx_import_return(c);}
"#;

fn start(label: &str) -> (Runner, Arc<Slots>) {
    let name = format!("Local\\psxrs-{label}-{}", std::process::id());
    let slots = Arc::new(Slots::create(&name).unwrap());
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).unwrap();
    let runner = Runner::start_source(label, &source, GUEST, &[(words::ENV, &name)]);
    (runner, slots)
}

fn next(slots: &Arc<Slots>, thread: usize) -> SlotRequest {
    let (send, receive) = mpsc::channel();
    let peer = Arc::clone(slots);
    let worker = std::thread::spawn(move || {
        let _ = send.send(peer.next_request(thread, Duration::ZERO));
    });
    let result = receive.recv_timeout(Duration::from_secs(5));
    if result.is_err() {
        slots.stop();
    }
    worker.join().unwrap();
    result.expect("bounded slot request").expect("live slot")
}

fn answer_control(runner: &mut Runner) -> String {
    loop {
        let line = runner.line();
        if !line.contains(" CALL 4294967295 0 ") {
            return line;
        }
        runner.say(&format!("RES {} RETURN I 0", request(&line)));
    }
}

#[test]
fn slots_carry_all_registers_and_nested_callbacks_retire_their_threads() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, slots) = start("runner-slots-nested");
    let main = next(&slots, 1);
    assert_eq!((main.thread, main.index, main.caller), (1, 0, 0x400010));
    assert_eq!(main.integers, [0x100, 0x101, 0x102, 0x103, 0x104, 0x105]);
    assert_eq!(main.stack, [0x200, 0x201, 0x202, 0x203]);
    for (i, xmm) in main.xmm.iter().enumerate() {
        assert_eq!(
            xmm.to_le_bytes(),
            std::array::from_fn(|j| (i * 16 + j) as u8)
        );
    }
    // Main waits in its slot while the host invokes a callback that itself imports.
    runner.say("REQ 80 1 INVOKE 500000 0");
    let outer = next(&slots, 2);
    runner.say("REQ 81 2 INVOKE 600000 0");
    let inner = next(&slots, 3);
    assert_eq!((outer.thread, inner.thread), (2, 3));
    assert!(main.request < outer.request && outer.request < inner.request);
    let float = (-13.25_f64).to_bits();
    slots.answer(3, words::FLOAT, float);
    assert_eq!(
        answer_control(&mut runner),
        format!("RES 81 CALL 0 {float:x}")
    );
    assert_eq!(slots.active(3), words::RETIRED);
    assert_eq!(slots.next_request(3, Duration::ZERO), None);
    slots.answer(2, words::INTEGER, 0x456);
    assert_eq!(answer_control(&mut runner), "RES 80 CALL 0 456");
    assert_eq!(slots.active(2), words::RETIRED);
    slots.answer(1, words::INTEGER, 0);
    assert!(answer_control(&mut runner).starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
}

/// GTA VI's command-buffer callback reads its caller's thread-local data: a library's callback
/// runs on the thread whose import asked for it (`Slots::call`), with that thread's fs and an
/// aligned frame, imports through the same slot while the import waits, and leaves the thread's
/// registers as they were (a clobbered rbx or fs would fault main).
#[test]
fn a_callback_runs_on_the_calling_thread_with_its_fs() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, slots) = start("runner-slots-callback");
    let main = next(&slots, 1);
    assert_ne!(main.thread_pointer, 0);
    slots.call(1, 0x80_0000, [1, 2, 3, 4]);
    let result = next(&slots, 1);
    assert_eq!((result.index, result.thread), (words::RESULT, 1));
    assert_eq!(result.integers[..2], [main.thread_pointer + 10, 0]);
    // A callback that imports: its call comes through main's own slot, then its result.
    slots.call(1, 0x60_0000, [0; 4]);
    let inner = next(&slots, 1);
    assert_eq!((inner.thread, inner.index), (1, 2));
    assert_eq!(inner.thread_pointer, main.thread_pointer);
    slots.answer(1, words::FLOAT, 7.5_f64.to_bits());
    let result = next(&slots, 1);
    assert_eq!(result.index, words::RESULT);
    assert_eq!(result.integers[..2], [7.5_f64.to_bits(), 0]);
    slots.answer(1, words::INTEGER, 0);
    assert!(answer_control(&mut runner).starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
    assert_eq!(slots.active(2), 0, "no thread was made for a callback");
}

/// Neptunia stopped at its 255th guest thread: ids were never reused, so `SPAWN` answered `ERROR`
/// once they reached `LX_THREADS` (X9-NEP). Host callbacks one after another, more than there
/// are ids, each on a thread that imports through its slot: ids come back round-robin, and each
/// reused slot carries its new thread's call.
#[test]
fn slot_ids_are_reused_past_the_thread_limit() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, slots) = start("runner-slots-reuse");
    next(&slots, 1);
    let ids = words::SLOTS - 2;
    for call in 0..ids + 46 {
        runner.say(&format!("REQ {:x} 1 INVOKE 500000 0", 0x100 + call));
        let thread = 2 + call % ids;
        // A reused slot reads retired until its new thread's first call (the host's door
        // starts a worker only for a slot in use).
        let started = std::time::Instant::now();
        while slots.active(thread) != words::IN_USE && started.elapsed().as_secs() < 5 {
            std::thread::yield_now();
        }
        let request = next(&slots, thread);
        assert_eq!((request.thread, request.index), (thread as u64, 1));
        slots.answer(thread, words::INTEGER, call as u64);
        let answer = format!("RES {:x} CALL 0 {call:x}", 0x100 + call);
        assert_eq!(answer_control(&mut runner), answer);
        assert_eq!(slots.active(thread), words::RETIRED);
    }
    slots.answer(1, words::INTEGER, 0);
    assert!(answer_control(&mut runner).starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
}

#[test]
fn slots_stop_wakes_a_guest_with_a_call_in_flight() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, slots) = start("runner-slots-stop");
    next(&slots, 1);
    // Well past the bounded spin: this exercises the guest's event wait, not just its poll.
    std::thread::sleep(Duration::from_millis(50));
    slots.stop();
    let done = runner.line();
    assert!(done.starts_with("DONE 1 "), "{done}");
    assert_eq!(runner.exit_code(), Some(1), "{}", runner.errors());
}

#[test]
fn slots_fault_mid_call_and_quit_with_multiple_calls_in_flight() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    for fault in [true, false] {
        let label = if fault {
            "runner-slots-fault"
        } else {
            "runner-slots-quit"
        };
        let (mut runner, slots) = start(label);
        next(&slots, 1);
        runner.say("REQ 80 1 INVOKE 500000 0");
        next(&slots, 2);
        if fault {
            runner.say("REQ 81 1 INVOKE 700000 0");
            assert_eq!(runner.exit_code().map(i32::cast_unsigned), Some(0xc0000005));
            assert!(runner.errors().contains("guest=3ffffff000"));
        } else {
            // Main's normal exit must end the callback still blocked in its import.
            slots.answer(1, words::INTEGER, 0);
            assert!(runner.line().starts_with("DONE 0 "));
            assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
        }
        slots.stop();
        assert_eq!(slots.next_request(1, Duration::ZERO), None);
        assert_eq!(slots.next_request(2, Duration::ZERO), None);
        assert_eq!(Arc::strong_count(&slots), 1);
    }
}
