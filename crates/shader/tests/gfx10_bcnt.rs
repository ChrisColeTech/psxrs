//! `s_bcnt1_i32_b64` of a mask read in a block narrower than the mask
//! (`translate/gfx10/lanes/ballot.rs`, outside every loop): the IR is evaluated for every thread
//! of two waves of 64 as the device runs it (`group_ir.rs`) against the ISA's counts.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::bcnt_program::{self, GROUP};
use gfx10_support::group_ir;
use shader::compile_dispatch;

#[test]
fn a_mask_read_by_a_narrower_block_counts_every_lane_of_the_wave() {
    let module = compile_dispatch(&bcnt_program::binary()).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    let stored = group_ir::stores_in_waves(module.program(), GROUP as usize, &[0; 4], 64);
    for thread in 0..GROUP {
        let found = stored[thread as usize].get(&(4 * thread)).copied();
        let wanted = bcnt_program::expected(thread);
        assert_eq!(found, Some(wanted), "thread {thread}");
    }
}
