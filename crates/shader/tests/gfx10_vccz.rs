//! `s_cbranch_vccz` where the lanes may disagree (`vccz_program.rs`, shaped like GTA VI's first
//! dispatch, 373d02fd): the 64-lane interpreter runs the block in every lane once one lane's
//! VCC bit is set, so the lanes whose bit is clear get the block's vector and scalar writes
//! too, which the translator's lane bit doesn't give them (`gpu gfx10_vccz`: 59 of 64 lanes
//! wrong). So the bit counts as the wave's for the scalar read only where it is shown the same
//! in every lane (`kept_words/vcc_branches.rs`): here the read of s5 is refused, and with the
//! same VCC in every lane translated (on the device, `gpu gfx10_vccz`).
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::vccz_program::{self, ALL, NONE, SPLIT};
use shader::compile_dispatch;

const NINE: u32 = 9;

#[test]
fn the_console_runs_the_block_in_every_lane_once_one_lane_s_bit_is_set() {
    // Lanes 0-4 set: every lane runs the block, lanes 5-63 too.
    assert!(
        vccz_program::expected(SPLIT)
            .iter()
            .all(|it| *it == [7, NINE])
    );
    assert!(
        vccz_program::expected(ALL)
            .iter()
            .all(|it| *it == [7, NINE])
    );
    // No lane set: the wave branches past it.
    assert!(vccz_program::expected(NONE).iter().all(|it| *it == [0, 0]));
}

#[test]
fn a_scalar_after_a_vcc_that_may_differ_between_lanes_is_refused() {
    let error = compile_dispatch(&vccz_program::binary(SPLIT)).expect_err("refused");
    assert!(
        error.to_string().contains("the wave's word may differ"),
        "{error}"
    );
    for same in [ALL, NONE] {
        compile_dispatch(&vccz_program::binary(same)).unwrap_or_else(|e| panic!("{e}"));
    }
}
