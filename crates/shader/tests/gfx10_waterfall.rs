//! Waterfall loops and `v_movrels_b32`, as GTA VI's pixel programs index registers: the
//! translation against the interpreter (one lane on), and the scalars a waterfall body wrote
//! refused after it. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::pixel::{agree, exporting};
use gfx10_support::world::World;
use shader::compile;

/// v10 = 1.0, v11 = 2.0, v12 = v0, v13 = v1 (the weights); v5 = the window's x as an
/// integer, `& 3`.
const FILL: [u32; 6] = [
    0x7e14_02f2,
    0x7e16_02f4,
    0x7e18_0300,
    0x7e1a_0301,
    0x7e0a_0f02,
    0x360a_0a83,
];
/// `s_mov_b64 s[4:5], exec`, `s_mov_b64 s[6:7], exec`; then the loop:
/// `v_readfirstlane_b32 s8, v5`, `v_cmpx_eq_u32 s8, v5`, `s_mov_b32 m0, s8`,
/// `v_movrels_b32 v0, v10`, `s_andn2_b64 s[6:7], s[6:7], exec`, `s_mov_b64 exec, s[6:7]`,
/// `s_cbranch_scc1` back; `s_mov_b64 exec, s[4:5]`.
const LOOP64: [u32; 10] = [
    0xbe84_047e,
    0xbe86_047e,
    0x7e10_0505,
    0x7da4_0a08,
    0xbefc_0308,
    0x7e00_870a,
    0x8a86_7e06,
    0xbefe_0406,
    0xbf85_fff9,
    0xbefe_0404,
];
/// The same with 32-bit masks (`exec_lo`).
const LOOP32: [u32; 10] = [
    0xbe84_037e,
    0xbe86_037e,
    0x7e10_0505,
    0x7da4_0a08,
    0xbefc_0308,
    0x7e00_870a,
    0x8a06_7e06,
    0xbefe_0306,
    0xbf85_fff9,
    0xbefe_0304,
];

#[test]
fn a_waterfall_loop_runs_its_body_once_with_the_lanes_own_value() {
    let program = agree(&[&FILL[..], &LOOP64].concat());
    if let Some(Err(message)) = support::validate(&program.compiled.spirv) {
        panic!("spirv-val: {message}");
    }
    let mut binary = exporting(&[&FILL[..], &LOOP32].concat());
    binary.registers.wave_size = 32;
    let program = Program::new(binary);
    for seed in 0..64 {
        let compared = program.compare(&World::new(seed, 16));
        compared.unwrap_or_else(|text| panic!("seed {seed}: {text}"));
    }
}

#[test]
fn a_scalar_the_body_wrote_is_refused_after_the_loop() {
    // v_mov_b32 v0, s8; v_mov_b32 v0, m0.
    for read in [0x7e00_0208, 0x7e00_027c] {
        let body = [&FILL[..], &LOOP64, &[read]].concat();
        let error = compile(&exporting(&body)).expect_err("refused").to_string();
        assert!(error.contains("a waterfall loop's last lanes"), "{error}");
    }
}

#[test]
fn a_relative_read_by_a_known_or_a_drawn_index() {
    // s_mov_b32 m0, 2: v12 itself. s_and_b32 m0, s0, 3: one of v10 to v13 by the user word.
    for index in [0xbefc_0382, 0x877c_8300] {
        agree(&[&FILL[..], &[index, 0x7e00_870a]].concat());
    }
}
