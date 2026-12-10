//! The lane path's lowerings of docs/16 §3's refusals on the device (docs/waves/W2c.md §2),
//! each against what GCN gives and against the wave model on the same dispatch. Opt-in:
//! `PSXRS_VULKAN=1`; run one at a time.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use lane_programs::binary;
use wave_memory::{GUEST, Memory, enabled};
use wave_programs::{
    LANE_SELECT, LOOP_RESOURCES, STORE_RESOURCES, UNEVEN_LOOP, buffer, lane_select_expected,
    uneven_loop_expected,
};

fn both(binary: &shader::ShaderBinary, resources: u32) -> (Memory, Memory) {
    let (lanes, waves) = (Memory::new(), Memory::new());
    gpu::execute_lane(binary, [1, 1, 1], &lanes).unwrap_or_else(|error| panic!("{error:?}"));
    gpu::execute_wave(binary, resources, [1, 1, 1], &waves)
        .unwrap_or_else(|error| panic!("{error:?}"));
    (lanes, waves)
}

/// An uneven loop that reads the other half's LDS word each turn: the group turns it as often
/// as its longest lane, and each turn every lane still looping reads before any writes, as
/// the wave's lockstep does.
#[test]
fn an_uneven_loop_reading_the_other_half_matches_gcn_and_the_wave_model() {
    if !enabled() {
        return;
    }
    let binary = binary(
        &UNEVEN_LOOP,
        buffer(GUEST, 0x1000),
        LOOP_RESOURCES,
        [64, 1, 1],
    );
    let (lanes, waves) = both(&binary, LOOP_RESOURCES);
    assert_eq!(lanes.read(64), uneven_loop_expected());
    assert_eq!(lanes.read(64), waves.read(64));
}

/// The VOP2 `v_readlane_b32`/`v_writelane_b32`, whose lane select is a scalar source: lane 37
/// (the high half) read, lane 3 written. Both paths decode it the same (`formats/vector.rs`).
#[test]
fn vop2_lane_reads_and_writes_match_gcn_and_the_wave_model() {
    if !enabled() {
        return;
    }
    let binary = binary(
        &LANE_SELECT,
        buffer(GUEST, 0x1000),
        STORE_RESOURCES,
        [64, 1, 1],
    );
    let (lanes, waves) = both(&binary, STORE_RESOURCES);
    assert_eq!(waves.read(64), lane_select_expected(), "the wave model");
    assert_eq!(lanes.read(64), lane_select_expected(), "the lane path");
}
