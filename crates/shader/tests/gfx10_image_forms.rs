//! gfx10 image forms in pixel programs, each compared with the interpreter in many worlds: the
//! world's texture hashes every address register in the hardware's order (`interpreter/
//! image.rs`, `read_address.rs`), so a form that reads the wrong register, in the wrong order
//! or the wrong number of them, or writes the wrong data registers, disagrees. Every module
//! passes `spirv-val`. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::pixel::{S_ENDPGM, pixel, refused};
use gfx10_support::world::World;
use shader::{ImageShape, SampleLevel, SampleOp, ValueKind};

/// exp mrt0, v0, v1, v2, v3 done vm
const EXPORT_FOUR: [u32; 2] = [0xf800_180f, 0x0302_0100];
/// v_mov_b32 v1, 0x103 (texel offset x 3, y 1); v5, v2; v6, v3; v7, v4; v8, v2; v9, v3.
const FILL: [u32; 7] = [
    0x7e02_02ff,
    0x0000_0103,
    0x7e0a_0302,
    0x7e0c_0303,
    0x7e0e_0304,
    0x7e10_0302,
    0x7e12_0303,
];

/// Runs `image` after `FILL`, exports v0 to v3 and compares in 64 worlds.
fn agree(image: &[u32]) -> Program {
    let words = [&FILL[..], image, &EXPORT_FOUR, &[S_ENDPGM]].concat();
    let program = Program::new(pixel(&words, 16));
    for seed in 0..64 {
        let compared = program.compare(&World::new(seed, 16));
        compared.unwrap_or_else(|text| panic!("{image:08x?}, seed {seed}: {text}"));
    }
    support::spirv_val(&program.compiled.spirv);
    program
}

/// The program's one image read.
fn read(program: &Program) -> &ValueKind {
    let ir = &program.compiled.ir;
    let reads = ir.values.iter().map(|value| &value.kind);
    let mut reads =
        reads.filter(|kind| matches!(kind, ValueKind::Sample { .. } | ValueKind::Texel { .. }));
    reads.next().expect("a read")
}

#[test]
fn every_sample_level_form_reads_its_registers_in_order() {
    for (words, level) in [
        // image_sample_l, _lz, _b, _d (2D), then _l with [v5, v2, v7] (NSA)
        (&[0xf090_0f08, 0x0040_0002][..], "lod"),
        (&[0xf09c_0f08, 0x0040_0002], "zero"),
        (&[0xf094_0f08, 0x0040_0002], "bias"),
        (&[0xf088_0f08, 0x0040_0002], "gradient"),
        (&[0xf090_0f0a, 0x0040_0005, 0x0000_0702], "lod"),
    ] {
        let program = agree(words);
        let ValueKind::Sample {
            level: found, op, ..
        } = read(&program)
        else {
            panic!("{words:08x?}");
        };
        assert_eq!(*op, SampleOp::Filter);
        let name = match found {
            SampleLevel::Lod(_) => "lod",
            SampleLevel::Zero => "zero",
            SampleLevel::Bias(_) => "bias",
            SampleLevel::Gradient { .. } => "gradient",
            SampleLevel::Implicit => "implicit",
        };
        assert_eq!(name, level, "{words:08x?}");
    }
}

#[test]
fn compares_and_offsets_read_the_reference_and_the_packed_offset() {
    for words in [
        // image_sample_c_lz v0, v[2:4]; image_sample_lz_o v[0:3], v[1:3];
        // image_sample_c_l_o v0, v[1:5]; image_sample_b_o v[0:3], v[1:4]
        [0xf0bc_0108, 0x0040_0002],
        [0xf0dc_0f08, 0x0040_0001],
        [0xf0f0_0108, 0x0040_0001],
        [0xf0d4_0f08, 0x0040_0001],
    ] {
        let program = agree(&words);
        let ValueKind::Sample { offset, .. } = read(&program) else {
            panic!("{words:08x?}");
        };
        let offsets = words[1] & 0xff == 1;
        assert_eq!(offset.is_some(), offsets, "{words:08x?}");
        if offsets {
            assert_eq!(offset.expect("an offset")[..2], [3, 1]);
        }
    }
}

#[test]
fn every_dimension_has_its_coordinates() {
    for (words, shape) in [
        // image_sample_lz 1D, 2D_ARRAY, CUBE; image_sample_d 1D and 2D_ARRAY (7 addresses)
        (&[0xf09c_0100, 0x0040_0002][..], ImageShape::Line),
        (&[0xf09c_0f28, 0x0040_0002], ImageShape::Layers),
        (&[0xf09c_0f18, 0x0040_0002], ImageShape::Layers),
        (&[0xf088_0f00, 0x0040_0002], ImageShape::Line),
        (&[0xf088_0f28, 0x0040_0002], ImageShape::Layers),
        // image_load 1D_ARRAY dmask 0x3, 2D_ARRAY dmask 0x7, image_load_mip 2D
        (&[0xf000_0320, 0x0000_0002], ImageShape::LineLayers),
        (&[0xf000_0728, 0x0000_0002], ImageShape::Layers),
        (&[0xf004_0f08, 0x0000_0002], ImageShape::Plane),
    ] {
        let program = agree(words);
        assert_eq!(
            program.compiled.resources.images[0].shape, shape,
            "{words:08x?}"
        );
    }
}

#[test]
fn gathers_read_one_channel_of_four_texels() {
    // image_gather4_lz dmask 0x2 (green); image_gather4_c_lz_o v[0:3], v[1:4] dmask 0x1
    for (words, channel) in [
        ([0xf11c_0208, 0x0040_0002], 1),
        ([0xf17c_0108, 0x0040_0001], 0),
    ] {
        let program = agree(&words);
        let ValueKind::Sample { op, .. } = read(&program) else {
            panic!("{words:08x?}");
        };
        assert_eq!(*op, SampleOp::Gather(channel));
    }
}

#[test]
fn d16_reads_pack_two_channels_to_a_register() {
    // image_sample_lz v[0:1], v[2:3] dmask:0xf d16
    agree(&[0xf09c_0f08, 0x8040_0002]);
}

/// a16: the coordinates and level are 16-bit halves after the 32-bit offset and derivatives.
#[test]
fn a16_unpacks_the_coordinates_and_the_level() {
    for words in [
        // image_sample_l v[2:3], image_sample_lz_o v[1:2], image_load v2, image_sample_d v[2:6]
        [0xf090_0f08, 0x4040_0002],
        [0xf0dc_0f08, 0x4040_0001],
        [0xf000_0f08, 0x4000_0002],
        [0xf088_0f08, 0x4040_0002],
    ] {
        agree(&words);
    }
}

#[test]
fn the_level_of_detail_is_two_numbers() {
    // image_get_lod v[0:1], v[2:3] dmask:0x3
    let program = agree(&[0xf180_0308, 0x0040_0002]);
    let ValueKind::Sample { op, .. } = read(&program) else {
        panic!("not a sample");
    };
    assert_eq!(*op, SampleOp::Lod);
}

#[test]
fn forms_without_a_rule_are_refused_by_name() {
    for (words, field, part) in [
        // image_load dim:2D_MSAA; image_gather4_l; image_sample with unorm
        (&[0xf000_0f30, 0x0000_0002][..], "image dimension", "D2Msaa"),
        (
            &[0xf110_0108, 0x0040_0002],
            "image flags",
            "a gather from a level",
        ),
        (&[0xf080_1f08, 0x0040_0002], "image flags", "unorm"),
        // image_get_resinfo with a16 (a level has no 16-bit form)
        (
            &[0xf038_0f08, 0x4000_0002],
            "address registers",
            "16-bit addresses",
        ),
    ] {
        let (found, text) = refused(words);
        assert_eq!(found, field, "{text}");
        assert!(text.contains(part), "{text}");
    }
}
