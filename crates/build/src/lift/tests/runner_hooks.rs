//! The real C runner's `lx_hook` against the Rust slots: the thread's registers out, a guest call
//! on the hooking thread in the middle, the host's registers and answer back; an `ERROR` answer
//! halts the thread. Opt-in (`PSXRS_LIFT_PROBE`): it compiles the runner.
use super::Runner;
use crate::constants::slots as words;
use crate::services::platform::{SlotRequest, Slots};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// Main sets its registers, hooks (id 5), then imports with what came back: rdi, rsi, rdx, rcx
/// as the host left them, r8 the hook's answer, r9 rbx (put back after the guest call).
const GUEST: &str = r#"#include "psxrs_cpu.h"
void lx_dispatch(Cpu*c){
  if(c->rip==0x800000){c->gpr[0]=c->gpr[7]+c->gpr[6]+c->gpr[2]+c->gpr[1];c->gpr[3]=0xdead;
   lx_import_return(c);return;}
  uint64_t top=c->gpr[4];c->gpr[4]-=0x100;lx_store(c,c->gpr[4],8,0x400010);
  for(int i=0;i<16;i++)if(i!=4)c->gpr[i]=0x1000+i;
  int h=lx_hook(c,5);if(c->halted)return;
  c->gpr[8]=(uint64_t)h;c->gpr[9]=c->gpr[3];lx_host_import(c,0);c->gpr[4]=top;
  if(!c->halted)lx_import_return(c);}
"#;

fn start(label: &str) -> (Runner, Arc<Slots>) {
    let name = format!("Local\\psxrs-{label}-{}", std::process::id());
    let slots = Arc::new(Slots::create(&name).unwrap());
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).unwrap();
    let runner = Runner::start_source(label, &source, GUEST, &[(words::ENV, &name)]);
    (runner, slots)
}

fn next(slots: &Arc<Slots>) -> SlotRequest {
    let (send, receive) = mpsc::channel();
    let peer = Arc::clone(slots);
    let worker = std::thread::spawn(move || {
        let _ = send.send(peer.next_request(1, Duration::ZERO));
    });
    let result = receive.recv_timeout(Duration::from_secs(5));
    if result.is_err() {
        slots.stop();
    }
    worker.join().unwrap();
    result.expect("bounded slot request").expect("live slot")
}

fn registers(request: &SlotRequest) -> [u64; 16] {
    std::array::from_fn(|index| (request.xmm[index / 2] >> (64 * (index % 2))) as u64)
}

#[test]
fn the_runners_hook_sends_its_registers_and_takes_the_hosts_back() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, slots) = start("runner-hook");
    let hook = next(&slots);
    assert_eq!(
        (hook.thread, hook.index, hook.integers[0]),
        (1, words::HOOK, 5)
    );
    let mut gpr = registers(&hook);
    for (index, register) in gpr.iter().enumerate() {
        if index != 4 {
            assert_eq!(*register, 0x1000 + index as u64);
        }
    }
    slots.call(1, 0x80_0000, [1, 2, 3, 4]);
    let result = next(&slots);
    assert_eq!(
        (result.index, result.integers[0], result.integers[1]),
        (words::RESULT, 10, 0)
    );
    (gpr[7], gpr[6], gpr[2]) = (0x77, 0x66, result.integers[0]);
    slots.answer_hook(1, &gpr, 1);
    let import = next(&slots);
    assert_eq!(import.index, 0);
    assert_eq!(import.integers, [0x77, 0x66, 10, 0x1001, 1, 0x1003]);
    slots.answer(1, words::INTEGER, 0);
    assert!(runner.line().starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
}

#[test]
fn a_hook_the_host_refuses_halts_its_thread() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (mut runner, slots) = start("runner-hook-refused");
    assert_eq!(next(&slots).index, words::HOOK);
    slots.answer(1, words::ERROR, 0);
    let done = runner.line();
    assert!(done.starts_with("DONE 1 "), "{done}");
    slots.stop();
    let _ = runner.exit_code();
}
