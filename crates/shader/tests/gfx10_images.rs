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

/// GTA VI's form: the S# built from constants (`s_movk_i32 s8, 0x400`, `s_bfm_b32 s9, 12, 12`,
/// `s_mov_b64 s[10:11], 0xaf00000`), then `image_sample` and `image_sample_a` (opcode 0xa0,
/// word 0 bit 0) of a 2D T#. The draw works the S# out.
#[test]
fn a_sampler_built_from_constants_is_worked_out_by_the_draw() {
    let build = [0xb008_0400, 0x9209_8c8c, 0xbe8a_04ff, 0x0af0_0000];
    for first in [0xf080_0f08, 0xf080_0f09] {
        let program = agree(&[&build[..], &[first, 0x0040_0002]].concat());
        let plan = &program.compiled.resources;
        assert!(
            plan.samplers.is_empty() && plan.built.len() == 1,
            "{plan:?}"
        );
        assert!(plan.built[0].sampler);
        let mut read = |address: u64| panic!("nothing is read: {address:#x}");
        let words = program.compiled.built_descriptors(&[0; 16], &mut read);
        assert_eq!(words.expect("the S#"), [[0x400, 0xff_f000, 0x0af0_0000, 0]]);
        support::spirv_val(&program.compiled.spirv);
    }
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
