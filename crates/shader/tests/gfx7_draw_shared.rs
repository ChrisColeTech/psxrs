//! A gfx7 draw's data share (docs/waves/M7.md §17): `ds_write_b32`/`ds_read_b32` at the
//! lane's own address become one `Private` array per invocation, since a fragment shader has
//! no `Workgroup` storage. An access that may be another invocation's is refused by name.
//! The words are the failing pixel program's own (First Light `e2a018cd`, bytes 0x780-0x7a0
//! and 0xb2c-0xb38).
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{ShaderStage, compile};
use support::binary;

/// `v_mbcnt_hi/lo_u32_b32` over all ones (the device subgroup lane), `lane << 2`,
/// `s_mov_b32 m0, 0x10000`, `ds_write_b32 v1, v0 offset:0`, `ds_read_b32 v0, v1 offset:0`.
const LANE_SCRATCH: [u32; 11] = [
    0xd248_0001, // v_mbcnt_hi_u32_b32 v1, -1, 0
    0x0001_00c1,
    0x4602_02c1, // v_mbcnt_lo_u32_b32 v1, -1, v1
    0x3402_0282, // v_lshlrev_b32 v1, 2, v1
    0xbefc_03ff, // s_mov_b32 m0, <literal>
    0x0001_0000,
    0xd834_0000, // ds_write_b32 v1, v0 offset:0
    0x0000_0001,
    0xd8d8_0000, // ds_read_b32 v0, v1 offset:0
    0x0000_0001,
    0xbf81_0000, // s_endpgm
];

fn pixel(words: &[u32]) -> shader::ShaderBinary {
    binary(ShaderStage::Pixel, words)
}

fn private_variables(spirv: &[u32]) -> usize {
    let mut at = 5;
    let mut found = 0;
    while let Some(&first) = spirv.get(at) {
        let words = (first >> 16) as usize;
        if words == 0 {
            break;
        }
        if first & 0xffff == 59 && spirv.get(at + 3) == Some(&6) {
            found += 1;
        }
        at += words;
    }
    found
}

#[test]
fn a_lane_reading_its_own_dword_is_a_private_array() {
    let compiled = compile(&pixel(&LANE_SCRATCH)).unwrap_or_else(|error| panic!("{error}"));
    // The dword is `lane`, over 32 subgroup lanes.
    assert_eq!(compiled.ir.draw_shared, Some(32));
    assert_eq!(private_variables(&compiled.spirv), 1);
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("{message}");
    }
}

#[test]
fn a_read_of_another_lanes_dword_is_refused() {
    let mut words = LANE_SCRATCH;
    words[8] = 0xd8d8_0004; // ds_read_b32 v0, v1 offset:4: lane + 1's dword
    let error = compile(&pixel(&words)).expect_err("refused").to_string();
    assert!(error.contains("another invocation's"), "{error}");
}
