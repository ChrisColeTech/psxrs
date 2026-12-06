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

/// `FILL` and `words` in a wave of 32, against the interpreter over 64 worlds.
fn agree32(words: &[u32]) {
    let mut binary = exporting(&[&FILL[..], words].concat());
    binary.registers.wave_size = 32;
    let program = Program::new(binary);
    for seed in 0..64 {
        let compared = program.compare(&World::new(seed, 16));
        compared.unwrap_or_else(|text| panic!("seed {seed}: {text}"));
    }
}

#[test]
fn a_waterfall_loop_runs_its_body_once_with_the_lanes_own_value() {
    let program = agree(&[&FILL[..], &LOOP64].concat());
    if let Some(Err(message)) = support::validate(&program.compiled.spirv) {
        panic!("spirv-val: {message}");
    }
    agree32(&LOOP32);
}

/// LLVM's shape: `s_mov_b64 s[4:5], exec`; the loop `v_readfirstlane_b32 s8, v5`,
/// `v_cmp_eq_u32_sdwa s[10:11], s8, v5`, `s_and_saveexec_b64 s[12:13], s[10:11]`,
/// `s_mov_b32 m0, s8`, `v_movrels_b32 v0, v10`, `s_andn2_b64 exec, s[12:13], s[10:11]`,
/// `s_cbranch_execnz` back; `s_mov_b64 exec, s[4:5]`.
const SAVEEXEC64: [u32; 10] = [
    0xbe84_047e,
    0x7e10_0505,
    0x7d84_0af9,
    0x0686_8a08,
    0xbe8c_240a,
    0xbefc_0308,
    0x7e00_870a,
    0x8afe_0a0c,
    0xbf89_fff8,
    0xbefe_0404,
];
/// The same in a wave of 32, compared into VCC (`v_cmp_eq_u32_e32 vcc_lo, s8, v5`,
/// `s_and_saveexec_b32 s12, vcc_lo`) and left by `s_xor_b32 exec_lo, exec_lo, s12`.
const SAVEEXEC32: [u32; 9] = [
    0xbe84_037e,
    0x7e10_0505,
    0x7d84_0a08,
    0xbe8c_3c6a,
    0xbefc_0308,
    0x7e00_870a,
    0x897e_0c7e,
    0xbf89_fff9,
    0xbefe_0304,
];
/// As GTA VI writes it: the scalar in `vcc_lo`, the compare in SDWA form
/// (`v_cmp_eq_u32_sdwa s[10:11], vcc_lo, v5`), `s_mov_b32 m0, vcc_lo`.
const SAVEEXEC_SDWA: [u32; 10] = [
    0xbe84_047e,
    0x7ed4_0505,
    0x7d84_0af9,
    0x0686_8a6a,
    0xbe8c_240a,
    0xbefc_036a,
    0x7e00_870a,
    0x8afe_0a0c,
    0xbf89_fff8,
    0xbefe_0404,
];

#[test]
fn llvms_waterfall_shape_runs_its_body_once_with_the_lanes_own_value() {
    for words in [SAVEEXEC64, SAVEEXEC_SDWA] {
        let program = agree(&[&FILL[..], &words].concat());
        if let Some(Err(message)) = support::validate(&program.compiled.spirv) {
            panic!("spirv-val: {message}");
        }
    }
    agree32(&SAVEEXEC32);
}

#[test]
fn llvms_shape_is_refused_when_the_body_touches_its_masks() {
    // The body also writes s_mov_b64 s[10:11], 0, reads the saved mask (s_mov_b64 s[14:15],
    // s[12:13]) or loads through a V# over the mask (buffer_load_dword v20, v0, s[8:11], 0
    // offen), so the lane's EXEC after its turn isn't shown off.
    let extras: [&[u32]; 3] = [&[0xbe8a_0480], &[0xbe8e_040c], &[0xe030_1000, 0x8002_1400]];
    for extra in extras {
        let mut words = SAVEEXEC64.to_vec();
        words.splice(7..7, extra.iter().copied());
        words[8 + extra.len()] = 0xbf89_fff8 - extra.len() as u32;
        let error = compile(&exporting(&[&FILL[..], &words].concat())).expect_err("refused");
        let error = error.to_string();
        assert!(error.contains("may differ between lanes"), "{error}");
    }
    // Read after the loop, the mask the last turn compared holds nothing readable:
    // v_cndmask_b32_e64 v0, 0, 1, s[10:11].
    let read = [0xd501_0000, 0x0029_0280];
    let error = compile(&exporting(&[&FILL[..], &SAVEEXEC64, &read].concat())).expect_err("no");
    assert!(
        error.to_string().contains("a waterfall loop's last lanes"),
        "{error}"
    );
}

/// GTA VI's third shape: `s_mov_b64 s[6:7], exec`; the loop `s_ff1_i32_b64 s8, s[6:7]`,
/// `v_readlane_b32 s16, v5, s8`, `v_cmp_eq_u32_sdwa s[10:11], s16, v5`, `s_and_saveexec_b64
/// s[12:13], s[10:11]`, `s_cbranch_execz` to the end, `s_mov_b32 m0, s16`, `v_movrels_b32
/// v0, v10`, then `s_andn2_b64 s[6:7], s[6:7], s[10:11]`, `s_mov_b64 exec, s[12:13]`,
/// `s_cbranch_scc1` back.
const FIRST_REMAINING64: [u32; 14] = [
    0xbe86_047e,
    0xbe88_1406,
    0xd760_0010,
    0x0200_1105,
    0x7d84_0af9,
    0x0686_8a10,
    0xbe8c_240a,
    0xbf88_0002,
    0xbefc_0310,
    0x7e00_870a,
    0x8a86_0a06,
    0xbefe_040c,
    0xbf85_fff4,
    0xbf80_0000,
];
/// The same in a wave of 32 (`s_ff1_i32_b32`, VCC, `exec_lo`).
const FIRST_REMAINING32: [u32; 12] = [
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

#[test]
fn the_first_remaining_shape_runs_its_body_once_with_the_lanes_own_value() {
    let program = agree(&[&FILL[..], &FIRST_REMAINING64].concat());
    if let Some(Err(message)) = support::validate(&program.compiled.spirv) {
        panic!("spirv-val: {message}");
    }
    agree32(&FIRST_REMAINING32);
    // What remains starts empty (s_mov_b64 s[6:7], 0), not EXEC: refused.
    let mut words = FIRST_REMAINING64.to_vec();
    words[0] = 0xbe86_0480;
    let error = compile(&exporting(&[&FILL[..], &words].concat())).expect_err("refused");
    assert!(
        error.to_string().contains("aren't EXEC at its start"),
        "{error}"
    );
    // After the loop the first lane's number holds nothing readable: v_mov_b32 v0, s8.
    let read = [&FILL[..], &FIRST_REMAINING64, &[0x7e00_0208]].concat();
    let error = compile(&exporting(&read)).expect_err("refused").to_string();
    assert!(error.contains("a waterfall loop's last lanes"), "{error}");
}

/// In a wave of 32 a mask is one register: a body writing the one after the saved mask
/// (`s_mov_b32 s13, s16`; GTA VI's VCC_LO beside a mask in VCC_HI) leaves it alone; one
/// reading the saved mask (`s_mov_b32 s14, s12`) is no waterfall loop: `s_ff1` is refused.
#[test]
fn a_wave_of_32_body_may_name_the_register_after_a_mask() {
    for (extra, accepted) in [(0xbe8d_0310, true), (0xbe8e_030c, false)] {
        let mut words = FIRST_REMAINING32.to_vec();
        words.insert(7, extra);
        (words[6], words[12]) = (0xbf88_0003, 0xbf85_fff4);
        if accepted {
            agree32(&words);
            continue;
        }
        let mut binary = exporting(&[&FILL[..], &words].concat());
        binary.registers.wave_size = 32;
        let error = compile(&binary).expect_err("refused").to_string();
        assert!(error.contains("s_ff1_i32_b32: reads Sgpr(6)"), "{error}");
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
