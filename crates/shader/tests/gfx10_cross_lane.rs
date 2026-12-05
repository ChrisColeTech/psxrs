//! Reads of other lanes (DPP16, permlanes; `translate/dpp.rs`): the 64-lane interpreter's
//! answers checked by hand, where they compile, and what is refused. The device run against
//! the interpreter is `gpu gfx10_cross_lane`. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::lane_program::{self, STORED};
use gfx10_support::pixel;
use shader::{Error, ValueKind, compile, compile_dispatch};

/// `v_mov_b32 v1, s0`, then `v_mov_b32_dpp v0, v1` with `bound_ctrl:1` and the pattern.
fn moved(pattern: u32) -> [u32; 3] {
    [0x7e02_0200, 0x7e00_02fa, 0xff08_0001 | pattern << 8]
}

const QUAD_SWAP: u32 = 0xb1;
const ROW_SHR_1: u32 = 0x111;

/// Lane `lane`'s copy of register `STORED[index]`.
fn at(found: &[u32], index: usize, lane: usize) -> u32 {
    found[lane * STORED.len() + index]
}

/// What `v1` holds in each lane, and whether a lane is on under the program's EXEC.
fn source(lane: usize) -> u32 {
    (lane as u32 * 0x30507).wrapping_add(0x55)
}

fn on(lane: usize) -> bool {
    lane & 5 != 0
}

#[test]
fn the_interpreter_reads_the_lanes_the_isa_names() {
    let found = lane_program::expected();
    // quad_perm [2,3,0,1] with bound_ctrl: lane 1 reads lane 3; lane 0 is off and keeps its
    // own number.
    assert!(on(1) && on(3) && !on(0));
    assert_eq!((at(&found, 0, 1), at(&found, 0, 0)), (source(3), 0));
    // row_shr:3 without bound_ctrl: lane 20 reads lane 17; lane 17 reads past its row's
    // start, and lane 21 reads lane 18, which is off: both keep their numbers.
    assert!(on(20) && on(17) && on(21) && !on(18));
    assert_eq!(at(&found, 1, 20), source(17));
    assert_eq!((at(&found, 1, 17), at(&found, 1, 21)), (17, 21));
    // row_ror:8 with an add: lane 33 adds lane 41's word (on) to its own number.
    assert_eq!(at(&found, 2, 33), source(41).wrapping_add(33));
    // v_permlanex16_b32 (bound_ctrl): lane 1 reads select 3 of the other row, lane 19.
    assert_eq!(at(&found, 10, 1), source(19));
    // row_shr:1 with row mask 0x5 and bank mask 0xa: lane 5 (row 0, bank 1) reads lane 4;
    // lane 1 (bank 0) keeps its number, and so does lane 21 (row 1).
    assert_eq!(at(&found, 8, 5), source(4));
    assert_eq!((at(&found, 8, 1), at(&found, 8, 21)), (1, 21));
    // ds_bpermute_b32 at 28 * lane + 12: lane 4 reads lane 31; lane 37 reads lane 6 of its
    // own half, 38; lane 1 reads lane 10, which is off, so 0.
    assert!(on(31) && on(38) && !on(10));
    assert_eq!(at(&found, 9, 4), source(31));
    assert_eq!((at(&found, 9, 37), at(&found, 9, 1)), (source(38), 0));
    assert_eq!(found.len(), STORED.len() * 64);
}

#[test]
fn the_lane_program_compiles_for_a_dispatch_and_validates() {
    let module = compile_dispatch(&lane_program::binary(64)).unwrap_or_else(|e| panic!("{e}"));
    let shuffles = module.program().values.iter();
    let shuffles = shuffles.filter(|value| matches!(value.kind, ValueKind::Shuffle { .. }));
    assert!(shuffles.count() >= 12);
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("{message}");
    }
}

#[test]
fn a_group_that_is_not_whole_subgroups_is_refused() {
    let Err(Error::Decode { reason, .. }) = compile_dispatch(&lane_program::binary(48)) else {
        panic!("a group of 48 compiled");
    };
    assert!(reason.contains("whole subgroups of 32"), "{reason}");
}

#[test]
fn a_pixel_program_reads_its_quad_only() {
    let compiled = compile(&pixel::exporting(&moved(QUAD_SWAP)));
    let compiled = compiled.unwrap_or_else(|error| panic!("{error}"));
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("{message}");
    }
    let Err(Error::Decode { reason, .. }) = compile(&pixel::exporting(&moved(ROW_SHR_1))) else {
        panic!("row_shr compiled in a pixel program");
    };
    assert!(reason.contains("outside its quad"), "{reason}");
}
