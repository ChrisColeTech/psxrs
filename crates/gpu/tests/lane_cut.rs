//! A lane dispatch cut at its last group barrier (`renderer/compute_lane_cut.rs`) on the
//! device: 64 groups (the fewest that are cut), each thread's store as GCN makes it, so the
//! shared memory the second half reads is the state at the barrier and the value the first
//! half carries is the one it found before a later store changed its word.
//! Opt-in: `PSXRS_VULKAN=1`; run one at a time.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/cut_programs.rs"]
mod cut_programs;
#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use cut_programs::{CUT_GROUP, cut_expected, cut_program};
use wave_memory::{GUEST, Memory, enabled};
use wave_programs::buffer;

const GROUPS: u32 = 64;

#[test]
fn a_cut_dispatch_stores_what_gcn_stores() {
    if !enabled() {
        return;
    }
    let threads = CUT_GROUP[0];
    let binary = cut_program(buffer(GUEST, GROUPS * threads * 4));
    let module = shader::compile_lane(&binary).expect("compiles");
    assert!(module.cut().is_ok(), "{:?}", module.cut().err());
    let memory = Memory::new();
    gpu::execute_lane(&binary, [GROUPS, 1, 1], &memory).unwrap_or_else(|error| panic!("{error:?}"));
    let stored = memory.read((GROUPS * threads) as usize);
    for group in 0..GROUPS {
        for thread in 0..threads {
            let at = (group * threads + thread) as usize;
            assert_eq!(
                stored[at],
                cut_expected(group, thread),
                "group {group} thread {thread}"
            );
        }
    }
}
