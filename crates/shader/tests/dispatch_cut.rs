//! A lane program cut at its last group barrier (`passes/cut.rs`): both halves compile and
//! validate, the shared load before the barrier is carried (a later store changes its word),
//! the thread number is computed again, and a program with no shared memory stays whole. The device
//! run that checks the stores is `gpu`'s `lane_cut.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::compile_lane;
use support::cut_programs::{CUT_GROUP, cut_program};
use support::lane_programs::{LOAD_ADD, RESOURCES, binary};
use support::wave_programs::buffer;

const AT: u64 = 0x1000_0000;

#[test]
fn a_program_with_a_last_barrier_is_cut_in_two_valid_halves() {
    let module = compile_lane(&cut_program(buffer(AT, 0x1000))).expect("compiles");
    let cut = module.cut().expect("cut");
    support::spirv_val(&cut.first);
    support::spirv_val(&cut.second);
    // 256 dwords of shared memory, and v4 (the neighbour's word, overwritten after it is
    // read) the one value carried; v0 is the thread's number, computed again.
    assert_eq!((cut.dwords, cut.carried), (256, 1));
    assert_eq!(cut.group_dwords, 256 + CUT_GROUP[0]);
    assert_eq!(cut.bytes([3, 1, 1]), 3 * u64::from(256 + CUT_GROUP[0]) * 4);
    assert_ne!(cut.binding, 0);
}

#[test]
fn a_program_with_no_shared_memory_stays_whole() {
    let mut user = buffer(AT, 0x100);
    user.extend(buffer(AT + 0x100, 0x100));
    let module = compile_lane(&binary(&LOAD_ADD, user, RESOURCES, [64, 1, 1]));
    let error = module
        .expect("compiles")
        .cut()
        .expect_err("whole")
        .to_string();
    assert!(error.contains("no group memory"), "{error}");
}
