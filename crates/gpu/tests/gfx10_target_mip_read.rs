#![allow(clippy::expect_used)]

//! GTA VI's run p15 (about 410 s): a dispatch (the mip-chain downsample's reader) binds the
//! drawn 2048 x 2048, 12-level SRGB target `0xfbd0360000` as a texture of levels 6 to 11. No
//! device.

use gpu::model::gfx10::descriptors::Image;
use gpu::model::gfx10::surfaces::{Format, Layout, Target};

const WORDS: [u32; 8] = [
    0xfbd0_3600,
    0xc140_0000,
    0x01ff_c1ff,
    0x91b6_6204,
    0,
    0x0070_00b0,
    0,
    0,
];

/// Run p23diag2: T# format 132 is the shared-exponent float (5_9_9_9, number type float).
#[test]
fn format_132_is_the_shared_exponent_float() {
    let words = [
        0xfb33_c700,
        0xc840_0000,
        0x0007_c007,
        0x9010_03ac,
        0,
        0x0070_0000,
        0,
        0,
    ];
    let texture = Image::from_words(words).expect("a texture").texture;
    assert_eq!((texture.data_format, texture.number_format), (34, 7));
    let layout = texture.surface().expect("a surface");
    assert_eq!(layout.element_bytes, 4);
}

/// Run p19: a 512 x 512 texture of 16-byte texels whose MAX_MIP says 12 levels has the ten its
/// size holds, not an error.
#[test]
fn a_max_mip_past_the_size_is_the_levels_it_holds() {
    let mut texture = Image::from_words(WORDS).expect("a texture").texture;
    (texture.width, texture.height, texture.pitch) = (512, 512, 512);
    (texture.data_format, texture.levels) = (14, 12);
    let layout = texture.surface().expect("a surface").layout();
    let layout = layout.expect("a layout");
    assert_eq!(layout.levels.len(), 10);
}

#[test]
fn a_texture_of_the_upper_levels_is_the_target() {
    let image = Image::from_words(WORDS).expect("a texture");
    let texture = image.texture;
    println!(
        "{}x{} data {} number {} levels {}..={} of {} layers {}..={} at {:#x} swizzle {}",
        texture.width,
        texture.height,
        texture.data_format,
        texture.number_format,
        texture.base_level,
        texture.last_level,
        texture.levels,
        texture.base_layer,
        texture.last_layer,
        texture.address,
        image.swizzle,
    );
    let layout = Layout {
        width: 2048,
        height: 2048,
        swizzle: 27,
        format: Format::Color {
            data: 10,
            number: 6,
            order: 0,
        },
        htile: 1_081_552_404_480,
        stencil: 0,
        levels: 12,
        level: 0,
    };
    let target = Target {
        address: 0xfb_d036_0000,
        layout,
    };
    assert_eq!((texture.data_format, texture.number_format), (4, 4));
    assert!(image.is_read(&target, true), "32-bit words over 8_8_8_8");
    assert!(!image.is(&target), "a draw's modules sample floats");
    let mut float = image;
    float.texture.number_format = 7;
    assert!(!float.is_read(&target, true), "a float read of the words");
    let mut half = image;
    half.texture.data_format = 2;
    assert!(!half.is_read(&target, true), "another size");
}
