//! gfx10 image reads: the instruction says which shape it addresses, and its coordinates may
//! be in separate registers. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::{agree, exporting, refused};
use shader::{ImageShape, compile};

/// image_sample v[0:3], ..., s[0:7], s[8:11] dmask:0xf, 2D at v[2:3] and at [v3, v2], then
/// 3D at v[2:4] and at [v3, v2, v4]. The interpreter's texture hashes its coordinates, so it
/// tells every order and register apart.
const SAMPLES: [(&[u32], ImageShape); 4] = [
    (&[0xf080_0f08, 0x0040_0002], ImageShape::Plane),
    (&[0xf080_0f0a, 0x0040_0003, 0x0002], ImageShape::Plane),
    (&[0xf080_0f10, 0x0040_0002], ImageShape::Volume),
    (&[0xf080_0f12, 0x0040_0003, 0x0402], ImageShape::Volume),
];

#[test]
fn samples_read_the_registers_and_shape_the_instruction_names() {
    for (words, shape) in SAMPLES {
        let program = agree(words);
        assert_eq!(program.compiled.resources.images[0].shape, shape);
        support::spirv_val(&program.compiled.spirv);
    }
}

#[test]
fn a_descriptor_of_another_shape_is_refused() {
    // T# types 9 (2D), 10 (3D) and 13 (2D array).
    for (words, shape) in SAMPLES {
        let (fits, other) = match shape {
            ImageShape::Volume => (10, 9),
            _ => (9, 10),
        };
        for (kind, accepted) in [(fits, true), (other, false), (13, false)] {
            let mut binary = exporting(words);
            binary.registers.assume_2d_images = false;
            binary.registers.user_sgprs[3] = kind << 28;
            match compile(&binary) {
                Ok(_) => assert!(accepted, "type {kind} for {shape:?}"),
                Err(error) => {
                    let text = error.to_string();
                    assert!(!accepted, "{text}");
                    assert!(text.contains(&format!("type {kind}, not {fits}")), "{text}");
                }
            }
        }
    }
}

#[test]
fn a_texel_read_takes_whole_numbers_and_writes_the_enabled_channels() {
    // v_cvt_u32_f32 v2, v2; v_cvt_u32_f32 v3, v3; image_load v[0:1], v[2:3], s[0:7]
    // dmask:0xa: channel 1 goes to v0.
    let program = agree(&[0x7e04_0f02, 0x7e06_0f03, 0xf000_0a08, 0x0000_0002]);
    support::spirv_val(&program.compiled.spirv);
}

#[test]
fn shapes_and_flags_without_a_rule_are_refused() {
    for (words, field, part) in [
        // image_load dim:1D; image_sample dim:2D_ARRAY, then 2D with unorm and with glc
        ([0xf000_0f00, 0x0000_0002], "image dimension", "D1"),
        ([0xf080_0f28, 0x0040_0002], "image dimension", "D2Array"),
        ([0xf080_1f08, 0x0040_0002], "image flags", "unorm"),
        ([0xf080_2f08, 0x0040_0002], "image flags", "glc"),
    ] {
        let (found, text) = refused(&words);
        assert_eq!(found, field, "{text}");
        assert!(text.contains(part), "{text}");
    }
}
