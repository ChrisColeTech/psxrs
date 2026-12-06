//! `v_readfirstlane_b32` in a wave of 64 of values GTA VI's mesh programs make the same in
//! every lane (`translate/gfx10/lanes.rs`): a load from one place in a program that writes no
//! memory (`translate/unwritten_memory.rs`), and a write after branches that met again, under
//! a branch on a value every lane has (`translate/truth_table.rs`, `gfx10/lanes/wrote.rs`).
//! `llvm-mc -mcpu=gfx1013 -mattr=+wavefrontsize64` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::exporting;
use shader::{Error, compile};

/// buffer_load_dword v1, off, s[0:3], 0 offset:16; s_waitcnt vmcnt(0);
/// v_readfirstlane_b32 s4, v1; v_mov_b32 v0, s4.
const LOAD: [u32; 5] = [
    0xe030_0010,
    0x8000_0100,
    0xbf8c_3f70,
    0x7e08_0501,
    0x7e00_0204,
];
/// buffer_store_dword v1, off, s[0:3], 0
const STORE: [u32; 2] = [0xe070_0000, 0x8000_0100];
/// v_cvt_u32_f32 v3, v2 (the pixel's x); v_lshlrev_b32 v3, 2, v3;
/// buffer_load_dword v1, v3, s[0:3], 0 offen: a place each lane has its own.
const LANE_PLACE: [u32; 4] = [0x7e06_0f02, 0x3406_0682, 0xe030_1000, 0x8000_0103];
/// v0 = 0, v4 = 0; c = x < 4: `s_and_saveexec`, `s_cbranch_execz` to the join; then the same
/// with x < 2, to the same join, past v3 = 1 (GTA VI's `66abe` shape); `s_mov_b64 exec, -1`;
/// `s_cmp_eq_u32 s0, 0` and `s_cbranch_scc1` past v4 = 7, `v_readfirstlane_b32 s4, v4`,
/// v0 = s4.
const JOINED: [u32; 16] = [
    0x7e00_0280,
    0x7e08_0280,
    0x7e02_0f02,
    0x7d88_0284,
    0xbe86_246a,
    0xbf88_0004,
    0x7d88_0282,
    0xbe88_246a,
    0xbf88_0001,
    0x7e06_0281,
    0xbefe_04c1,
    0xbf06_8000,
    0xbf85_0003,
    0x7e08_0287,
    0x7e08_0504,
    0x7e00_0204,
];

fn passes(body: &[u32]) {
    let compiled = compile(&exporting(body)).unwrap_or_else(|error| panic!("{error}"));
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("spirv-val: {message}");
    }
}

fn refused(body: &[u32]) -> String {
    let Err(Error::Decode { reason, .. }) = compile(&exporting(body)) else {
        panic!("compiled");
    };
    reason
}

#[test]
fn a_load_from_one_place_in_a_program_that_writes_no_memory_is_the_same_in_every_lane() {
    passes(&LOAD);
}

/// Another thread may store between two lanes' loads: translated again without the rule.
#[test]
fn a_program_that_writes_memory_keeps_its_loads_apart() {
    let reason = refused(&[&LOAD[..], &STORE].concat());
    assert!(reason.contains("may differ between lanes"), "{reason}");
}

#[test]
fn a_load_from_each_lanes_own_place_differs() {
    let words = [&LANE_PLACE[..], &LOAD[2..]].concat();
    let reason = refused(&words);
    assert!(reason.contains("may differ between lanes"), "{reason}");
}

/// The predicate after the two skips is always true, though not written so; EXEC is then
/// every lane, and the scalar branch's condition holds in every lane that reads.
#[test]
fn a_write_after_branches_that_met_again_is_read_from_every_lane() {
    passes(&JOINED);
}
