//! `v_ldexp_f32` and `v_cvt_rpi_i32_f32` (GTA VI's `v_ldexp_f32` is in 143 programs) as the
//! translation against the interpreter (one lane on, many worlds), the interpreter taking the
//! exact product rounded once and the floor of the exact sum. The exponents run from -255 to
//! 256, the sources are the world's own floats and larger ones (the same shifted by exponent
//! bits). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::agree;

/// v_mov_b32 v10, v0; v_and_b32 v11, 0x1ff, v1; v_sub_nc_u32 v11, 0x100, v11: the exponent is
/// (256 - (v1 & 0x1ff)), from -255 to 256.
const SETUP: [u32; 5] = [
    0x7e14_0300,
    0x3616_02ff,
    0x0000_01ff,
    0x4c16_16ff,
    0x0000_0100,
];
/// The same with v10 = v1's bits shifted left by 3 (a different exponent for the source).
/// v_lshlrev_b32 v10, 3, v1
const WIDER: u32 = 0x3414_0283;
/// v_mov_b32 v0, v12
const EXPORT: u32 = 0x7e00_030c;

#[test]
fn ldexp_gives_the_exact_product() {
    // v_ldexp_f32 v12, v10, v11; -v10; |v10| with mul:2 (the output scale)
    let forms = [
        [0xd762_000c, 0x0202_170a],
        [0xd762_000c, 0x2202_170a],
        [0xd762_010c, 0x0a02_170a],
    ];
    for form in forms {
        agree(&[&SETUP[..], &form, &[EXPORT]].concat());
        // Exponent bits in the source: v10 = v1 << 3 after the setup (v11 stays).
        agree(&[&SETUP[..], &[WIDER], &form, &[EXPORT]].concat());
    }
}

#[test]
fn rpi_gives_the_floor_of_the_sum_with_one_half() {
    // v_cvt_rpi_i32_f32 v12, v10 (the short form), and v12, -v10 (the long form)
    let forms: [&[u32]; 2] = [&[0x7e18_190a], &[0xd58c_000c, 0x2201_010a]];
    for form in forms {
        agree(&[&SETUP[..], form, &[EXPORT]].concat());
        agree(&[&SETUP[..], &[WIDER], form, &[EXPORT]].concat());
    }
}
