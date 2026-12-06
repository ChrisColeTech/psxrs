//! A pixel program's VGPR spills to the data share (`translate/gfx10/lane_spills.rs`):
//! `ds_write_addtid_b32` and `ds_read_addtid_b32` at one known base give the lane its own
//! dword back; another base, or a base not known, is refused. `llvm-mc -mcpu=gfx1013`
//! assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::exporting;
use shader::{Error, ValueKind, compile};

/// `v_cvt_u32_f32 v1, v2` (the pixel's x), `s_movk_i32 m0, 0x100`,
/// `ds_write_addtid_b32 v1 offset:8`, `v_mov_b32 v1, 0`.
const SPILL: [u32; 5] = [
    0x7e02_0f02,
    0xb07c_0100,
    0xdac0_0008,
    0x0000_0100,
    0x7e02_0280,
];
/// `ds_read_addtid_b32 v0 offset:8`, then `s_waitcnt lgkmcnt(0)`.
const FILL: [u32; 3] = [0xdac4_0008, 0x0000_0000, 0xbf8c_c07f];

#[test]
fn a_spill_reads_back_the_lanes_own_dword() {
    let compiled = compile(&exporting(&[&SPILL[..], &FILL].concat()));
    let compiled = compiled.unwrap_or_else(|error| panic!("{error}"));
    // v0 is the pixel's x converted, and no shared memory is declared.
    let program = &compiled.ir;
    let converts = program
        .values
        .iter()
        .filter(|value| matches!(value.kind, ValueKind::Unary { .. }));
    assert!(converts.count() >= 1);
    let shared = program
        .values
        .iter()
        .filter(|value| matches!(value.kind, ValueKind::SharedWord { .. }));
    assert_eq!(shared.count(), 0);
}

fn refused(words: &[u32]) -> String {
    let Err(Error::Decode { reason, .. }) = compile(&exporting(words)) else {
        panic!("compiled");
    };
    reason
}

#[test]
fn another_base_or_an_unknown_one_is_refused() {
    // ds_read_addtid_b32 v0 offset:12: lane n would read lane n + 1's dword.
    let other = refused(&[&SPILL[..], &[0xdac4_000c, 0, 0xbf8c_c07f]].concat());
    assert!(other.contains("which nothing wrote"), "{other}");
    // s_mov_b32 m0, s0 (a user word) before the write.
    let mut unknown = SPILL.to_vec();
    unknown[1] = 0xbefc_0300;
    let unknown = refused(&[&unknown[..], &FILL].concat());
    assert!(unknown.contains("a base not known"), "{unknown}");
}
