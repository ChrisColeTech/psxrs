//! `v_movreld_b32` in a waterfall loop, as GTA VI's programs fill an array of registers by an
//! index (`43532242`): the translation against the interpreter (one lane on), the vector
//! moves the scheduler put between the loop's `s_andn2` and its restore of EXEC, and the
//! refusals (an index with no known largest value). `llvm-mc -mcpu=gfx1013` assembled the
//! words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::{agree, exporting};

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
/// `s_mov_b64 s[4:5], exec`, `s_mov_b64 s[6:7], exec`; the loop `v_readfirstlane_b32 s8, v5`,
/// `v_cmpx_eq_u32 s8, v5`, `s_mov_b32 m0, s8`, `v_movreld_b32 v20, v12`,
/// `s_andn2_b64 s[6:7], s[6:7], exec`, `v_movreld_b32 v21, v13`, `s_mov_b64 exec, s[6:7]`,
/// `s_cbranch_scc1` back; `s_mov_b64 exec, s[4:5]`.
const WRITE: [u32; 11] = [
    0xbe84_047e,
    0xbe86_047e,
    0x7e10_0505,
    0x7da4_0a08,
    0xbefc_0308,
    0x7e28_850c,
    0x8a86_7e06,
    0x7e2a_850d,
    0xbefe_0406,
    0xbf85_fff8,
    0xbefe_0404,
];
/// The same loop with the removal after both writes, as LLVM's shape has it.
const WRITE_PLAIN: [u32; 11] = [
    0xbe84_047e,
    0xbe86_047e,
    0x7e10_0505,
    0x7da4_0a08,
    0xbefc_0308,
    0x7e28_850c,
    0x7e2a_850d,
    0x8a86_7e06,
    0xbefe_0406,
    0xbf85_fff8,
    0xbefe_0404,
];
/// `s_mov_b64 s[6:7], exec` and the loop of `v_movrels_b32 v0, v20` (the second form, `v21`
/// at `READ_SECOND`), then `s_mov_b64 exec, s[4:5]`.
const READ: [u32; 9] = [
    0xbe86_047e,
    0x7e10_0505,
    0x7da4_0a08,
    0xbefc_0308,
    0x7e00_8714,
    0x8a86_7e06,
    0xbefe_0406,
    0xbf85_fff9,
    0xbefe_0404,
];
const READ_SECOND: u32 = 0x7e00_8715;

#[test]
fn an_array_filled_by_an_index_is_read_back_by_it() {
    for write in [WRITE, WRITE_PLAIN] {
        agree(&[&FILL[..], &write, &READ].concat());
        let mut second = READ;
        second[4] = READ_SECOND;
        let program = agree(&[&FILL[..], &write, &second].concat());
        if let Some(Err(message)) = support::validate(&program.compiled.spirv) {
            panic!("spirv-val: {message}");
        }
    }
}

#[test]
fn an_index_with_no_known_largest_value_is_refused() {
    // `s_mov_b32 m0, s0` (a user word: nothing bounds it), `v_movreld_b32 v20, v0`.
    let words = [0xbefc_0300, 0x7e28_8500];
    let error = shader::compile(&exporting(&words)).expect_err("refused");
    assert!(
        error.to_string().contains("no known largest value"),
        "{error}"
    );
}
