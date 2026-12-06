//! `s_wqm_b32`, `s_quadmask_b32` and `s_quadmask_b64`: on words against the interpreter (the
//! ISA's bit rule), on a lane mask translated only while unused. `llvm-mc -mcpu=gfx1013`
//! assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::{agree, exporting};
use shader::compile;

/// On the user words s0 to s3 (any bits): `s_wqm_b32 s8, s0`, `s_cselect_b32 s12, 1, 2`
/// (SCC), `s_quadmask_b32 s9, s1`, `s_quadmask_b64 s[10:11], s[2:3]`.
const WORDS: [u32; 4] = [0xbe88_0900, 0x850c_8281, 0xbe89_2c01, 0xbe8a_2d02];

#[test]
fn on_words_each_is_the_isas_bit_rule() {
    // v_mov_b32 v0, s8 / s9 / s10 / s11 / s12.
    for register in 8..=12 {
        agree(&[&WORDS[..], &[0x7e00_0200 | register]].concat());
    }
    // SCC of each quad mask: s_cselect_b32 s12, 1, 2 after it.
    for form in [0xbe89_2c01, 0xbe8a_2d02] {
        agree(&[form, 0x850c_8281, 0x7e00_020c]);
    }
}

/// `v_cmp_lt_f32 vcc, 0.5, v2`, `s_mov_b64 s[6:7], vcc`, `s_quadmask_b64 vcc, s[6:7]`,
/// `s_lshl_b32 vcc_lo, vcc_lo, 12`: GTA VI's shape.
const OF_A_MASK: [u32; 4] = [0x7c02_04f0, 0xbe86_046a, 0xbeea_2d06, 0x8f6a_8c6a];

#[test]
fn the_quad_mask_of_a_lane_mask_translates_while_unused() {
    // s_mov_b32 vcc_lo, 0 replaces it; v_mov_b32 v0, v2.
    let body = [&OF_A_MASK[..], &[0xbeea_0380, 0x7e00_0302]].concat();
    compile(&exporting(&body)).unwrap_or_else(|error| panic!("{error}"));
    // v_mov_b32 v0, vcc_lo uses it.
    let body = [&OF_A_MASK[..], &[0x7e00_026a]].concat();
    let error = compile(&exporting(&body)).expect_err("refused").to_string();
    assert!(
        error.contains("s_quadmask of a lane mask is used"),
        "{error}"
    );
}

#[test]
fn whole_quads_of_a_wave32_mask_is_the_lanes_bit() {
    // As GTA VI's pixel programs start: s_mov_b32 s1, exec_lo; s_wqm_b32 exec_lo, exec_lo;
    // v_mov_b32 v0, v2; s_mov_b32 exec_lo, s1 (before the export).
    let body = [0xbe81_037e, 0xbefe_097e, 0x7e00_0302, 0xbefe_0301];
    let mut binary = exporting(&body);
    binary.registers.wave_size = 32;
    compile(&binary).unwrap_or_else(|error| panic!("{error}"));
}
