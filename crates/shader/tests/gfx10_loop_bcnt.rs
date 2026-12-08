//! `s_bcnt1_i32_b64` of a mask made inside a loop whose lanes leave at different turns
//! (`translate/exec_masked.rs`, `translate/carry.rs` `group_again`): the IR is evaluated for
//! every thread of two waves of 64, the loop turning until no thread of the group wants
//! another turn, against the ISA's counts.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::group_ir;
use gfx10_support::loop_bcnt_program::{self, GROUP};
use shader::{SubgroupOp, ValueKind, compile_dispatch};

#[test]
fn a_mask_counted_in_a_loop_the_lanes_leave_unevenly_counts_the_lanes_still_in() {
    let module = compile_dispatch(&loop_bcnt_program::binary()).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    let program = module.program();
    let voted = |kind: &ValueKind| matches!(kind, ValueKind::Subgroup(SubgroupOp::AnyInGroup, _));
    assert!(
        program.values.iter().any(|value| voted(&value.kind)),
        "a group vote"
    );
    let stored = group_ir::stores_in_waves(program, GROUP as usize, &[0; 4], 64);
    for thread in 0..GROUP {
        let found = stored[thread as usize].get(&(4 * thread)).copied();
        let wanted = loop_bcnt_program::expected(thread);
        assert_eq!(found, Some(wanted), "thread {thread}");
    }
}
