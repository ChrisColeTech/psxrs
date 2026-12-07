//! A waterfall loop in the else arm of an `if`, as GTA VI's compute programs write it: what
//! remains is a copy of EXEC taken after `s_cbranch_execz` skipped the arm, so after the join
//! it is a select of EXEC and the old word (`translate/waterfall_entry.rs`). Words by hand, from
//! the encodings of `gfx10_waterfall`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::pixel::exporting;
use gfx10_support::world::World;
use shader::compile;

/// v10 = 1.0, v11 = 2.0, v12 = v0, v13 = v1, v5 = x as an integer `& 3`.
const FILL: [u32; 6] = [
    0x7e14_02f2,
    0x7e16_02f4,
    0x7e18_0300,
    0x7e1a_0301,
    0x7e0a_0f02,
    0x360a_0a83,
];
/// `v_cvt_f32_u32 v0, v5`: v0 holds a value of the lane (a pixel program's v0 starts as an
/// interpolation input, which a write replaces whatever the lane).
const FIRST: u32 = 0x7e00_0d05;
/// `v_cmp_eq_u32 vcc_lo, 2, v5`; `s_mov_b32 s16, vcc_lo`: the lanes of the `if`.
const CONDITION: [u32; 2] = [0x7d84_0a82, 0xbe90_036a];
/// `s_and_saveexec_b32 s17, s16`; `s_cbranch_execz` over one word; `v_mov_b32 v0, v11`.
const THEN: [u32; 3] = [0xbe91_3c10, 0xbf88_0001, 0x7e00_030b];
/// `s_andn2_b32 exec_lo, s17, exec_lo`: the else arm's lanes.
const ELSE: u32 = 0x8a7e_7e11;
/// `s_cbranch_execz` over the twelve words below.
const SKIP: u32 = 0xbf88_000c;
/// `s_mov_b32 s6, exec_lo`; then `s_ff1_i32_b32 s8, s6`, `v_readlane_b32 s16, v5, s8`,
/// `v_cmp_eq_u32 vcc_lo, s16, v5`, `s_and_saveexec_b32 vcc_hi, vcc_lo`, `s_cbranch_execz`,
/// `s_mov_b32 m0, s16`, `v_movrels_b32 v0, v10`, `s_andn2_b32 s6, s6, vcc_lo`,
/// `s_mov_b32 exec_lo, vcc_hi`, `s_cbranch_scc1` back.
const LOOP: [u32; 12] = [
    0xbe86_037e,
    0xbe88_1306,
    0xd760_0010,
    0x0200_1105,
    0x7d84_0a10,
    0xbe8c_3c6a,
    0xbf88_0002,
    0xbefc_0310,
    0x7e00_870a,
    0x8a06_6a06,
    0xbefe_030c,
    0xbf85_fff5,
];
/// `s_mov_b32 exec_lo, s17`: the join.
const JOIN: u32 = 0xbefe_0311;

fn program(words: &[u32]) -> shader::ShaderBinary {
    let mut binary = exporting(&[&FILL[..], &[FIRST], words].concat());
    binary.registers.wave_size = 32;
    binary
}

/// The followed lane against the interpreter over 64 worlds: the lane is in the `if` or in the
/// loop, with whichever of the four indices its pixel has.
#[test]
fn a_waterfall_loop_in_an_else_arm_agrees_with_the_interpreter() {
    let words = [&CONDITION[..], &THEN, &[ELSE, SKIP], &LOOP, &[JOIN]].concat();
    let compared = Program::new(program(&words));
    for seed in 0..64 {
        let result = compared.compare(&World::new(seed, 16));
        result.unwrap_or_else(|text| panic!("seed {seed}: {text}"));
    }
    if let Some(Err(message)) = support::validate(&compared.compiled.spirv) {
        panic!("spirv-val: {message}");
    }
}

/// The loop with `extra` in its body, the branches' distances made longer by its words.
fn with_in_body(extra: &[u32]) -> Vec<u32> {
    let mut loop_ = LOOP.to_vec();
    let more = extra.len() as u32;
    (loop_[6], loop_[11]) = (loop_[6] + more, loop_[11] - more);
    loop_.splice(9..9, extra.iter().copied());
    [&CONDITION[..], &THEN, &[ELSE, SKIP + more], &loop_, &[JOIN]].concat()
}

/// A body's V# is four registers: one below what remains (`s[0:3]`, what remains is `s6`) is
/// no part of the masks, and one over it (`s[4:7]`) is, so no waterfall loop is shown.
#[test]
fn a_v_number_beside_the_masks_is_no_part_of_them() {
    // buffer_load_dword v20, v0, s[0:3], 0 offen; the same through s[4:7].
    let below = with_in_body(&[0xe030_1400, 0x8000_0000]);
    compile(&program(&below)).expect("a V# below the mask");
    let over = with_in_body(&[0xe030_1400, 0x8001_0000]);
    let error = compile(&program(&over)).expect_err("refused").to_string();
    assert!(error.contains("reads Sgpr(6)"), "{error}");
}

/// A copy of EXEC taken before the `if` holds lanes the else arm doesn't run: a lane there is
/// never removed from what remains, and the loop would not end. Refused.
#[test]
fn a_copy_taken_before_the_if_is_refused() {
    let mut loop_ = LOOP;
    // The copy comes first (`s_mov_b32 s6, exec_lo`) and the loop doesn't take one.
    let copy = loop_[0];
    loop_[0] = 0xbf80_0000;
    let words = [
        &[copy][..],
        &CONDITION,
        &THEN,
        &[ELSE, SKIP],
        &loop_,
        &[JOIN],
    ]
    .concat();
    let error = compile(&program(&words)).expect_err("refused").to_string();
    assert!(error.contains("aren't EXEC at its start"), "{error}");
}
