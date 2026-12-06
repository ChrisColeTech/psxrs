//! `v_cvt_pk_u8_f32`: a float rounded to nearest even, held to a byte, packed into a word,
//! against the interpreter in 64 worlds (the window's x and y are halves: every one a tie;
//! times 4 past 255; negated; NaN-free differences). `llvm-mc -mcpu=gfx1013` assembled the
//! words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::agree;

/// `v_mul_f32 v5, 4.0, v2`; `v_sub_f32 v6, v2, v3`.
const SETUP: [u32; 2] = [0x100a_04f6, 0x080c_0702];

const FORMS: [[u32; 2]; 4] = [
    [0xd55e_0000, 0x040d_0302], // v_cvt_pk_u8_f32 v0, v2, 1, v3
    [0xd55e_0000, 0x040c_0105], // v_cvt_pk_u8_f32 v0, v5, s0, v3
    [0xd55e_0000, 0x2411_0702], // v_cvt_pk_u8_f32 v0, -v2, 3, v4
    [0xd55e_0100, 0x0006_0306], // v_cvt_pk_u8_f32 v0, |v6|, v1, s1
];

#[test]
fn each_form_packs_the_byte_the_interpreter_packs() {
    for form in FORMS {
        agree(&[&SETUP[..], &form].concat());
    }
}
