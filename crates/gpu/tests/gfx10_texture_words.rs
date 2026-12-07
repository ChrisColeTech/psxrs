#![allow(clippy::expect_used)]

//! What a PS5 texture's words say about linear rows in memory, and what isn't taken. There is
//! no device. `gfx10_linear` draws such textures.

#[path = "support/gfx10_textured.rs"]
mod textured;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use gpu::model::gfx10::descriptors::Image;
use gpu::model::gfx10::surfaces::{Format, LINEAR, Layout, Target};
use textured::{plane, texture};

const AT: u64 = 0x8_be7f_9d00;
const IDENTITY: u32 = 0xfac;
const SIZE: (u32, u32) = (64, 64);

#[test]
fn a_row_is_padded_to_256_bytes() {
    for (words, pitch, bytes) in [
        (plane(AT, (1344, 720)), 1536, 1536 * 720),
        (plane(AT, (672, 360)), 768, 768 * 360),
        (plane(AT, (256, 3)), 256, 256 * 3),
        (texture(AT, (100, 64), IDENTITY, 0), 128, 512 * 64),
    ] {
        let image = Image::from_words(words).expect("a texture");
        let texture = image.in_memory().expect("linear");
        assert_eq!(texture.address, AT);
        let layout = texture.surface().and_then(|surface| surface.layout());
        let layout = layout.expect("a layout");
        assert_eq!((layout.levels[0].pitch, layout.bytes), (pitch, bytes));
    }
}

/// A linear surface's levels run from the smallest, each row padded to 256 bytes; a block
/// format's rows are rows of blocks; a volume's slices and a cube's faces are slabs that each
/// hold the whole chain (AnyPS5 `FillLinearMipLayout`).
#[test]
fn linear_chains_volumes_and_blocks_are_laid_out() {
    // 64 x 64 of 4 bytes, three levels: 64 elements a row (256 bytes), 32 -> 64, 16 -> 64.
    let mut chain = texture(AT, SIZE, IDENTITY, 0);
    chain[3] |= 2 << 16;
    chain[5] |= 2 << 4;
    let image = Image::from_words(chain).expect("a chain");
    let layout = image
        .in_memory()
        .expect("linear")
        .surface()
        .expect("surface");
    let layout = layout.layout().expect("a layout");
    let offsets = layout.levels.iter().map(|it| it.offset).collect::<Vec<_>>();
    let (smallest, middle) = (64 * 16 * 4, 64 * 32 * 4);
    assert_eq!(offsets, [smallest + middle, smallest, 0]);
    assert_eq!(layout.bytes, smallest + middle + 64 * 64 * 4);
    // A volume of five slices is five slabs of the chain.
    let mut volume = chain;
    volume[3] = volume[3] & 0x0fff_ffff | 10 << 28;
    volume[4] = 4;
    let image = Image::from_words(volume).expect("a volume");
    let surface = image
        .in_memory()
        .expect("linear")
        .surface()
        .expect("surface");
    let layout = surface.layout().expect("a layout");
    assert_eq!(layout.bytes, 5 * (smallest + middle + 64 * 64 * 4));
    assert_eq!(layout.levels[0].slices, 5);
    assert_eq!(layout.levels[1].slices, 2);
    // A cube is six faces, as an array is.
    let mut cube = texture(AT, SIZE, IDENTITY, 0);
    cube[3] = cube[3] & 0x0fff_ffff | 11 << 28;
    let image = Image::from_words(cube).expect("a cube");
    assert_eq!(image.texture.last_layer, 5);
    let surface = image
        .in_memory()
        .expect("linear")
        .surface()
        .expect("surface");
    assert_eq!(surface.layers, 6);
    assert_eq!(surface.layout().expect("a layout").bytes, 6 * 64 * 64 * 4);
}

/// Word 4 could hold another pitch, so it must be 0.
#[test]
fn another_channel_layout_pitch_or_level_is_refused() {
    let mut green = plane(AT, SIZE);
    green[3] = (green[3] & !7) | 5;
    let image = Image::from_words(green).expect("a texture");
    let error = image.in_memory().expect_err("of one channel");
    assert!(error.contains("of one channel"), "{error}");
    // A swizzle mode the PS5 doesn't have (28) has no rule (`tiling::Swizzle`).
    let mut tiled = plane(AT, SIZE);
    tiled[3] |= 28 << 20;
    let image = Image::from_words(tiled).expect("a texture");
    let surface = image
        .in_memory()
        .expect("swizzled")
        .surface()
        .expect("a surface");
    let error = surface.layout().expect_err("mode 28").to_string();
    assert!(error.contains("swizzle mode 28"), "{error}");
    let mut pitched = plane(AT, SIZE);
    pitched[4] = 255;
    // Levels shown from one past the surface's last (word 5 holds one level).
    let mut levels = plane(AT, SIZE);
    levels[3] |= 1 << 12 | 1 << 16;
    let mut format = plane(AT, SIZE);
    // 8_USCALED: the modules read floats.
    format[1] += 2 << 20;
    for words in [pitched, levels, format] {
        assert!(Image::from_words(words).is_err(), "{words:08x?}");
    }
}

#[test]
fn a_texture_is_a_target_only_with_its_address_size_and_format() {
    let (data, number, order) = (10, 0, 0);
    let layout = Layout {
        width: SIZE.0,
        height: SIZE.1,
        swizzle: LINEAR,
        format: Format::Color {
            data,
            number,
            order,
        },
        htile: 0,
        stencil: 0,
        levels: 1,
        level: 0,
    };
    let address = AT;
    let target = Target { address, layout };
    for (words, same) in [
        (texture(AT, SIZE, IDENTITY, 0), true),
        (plane(AT, SIZE), false),
        (texture(AT + 0x100, SIZE, IDENTITY, 0), false),
        (texture(AT, (64, 63), IDENTITY, 0), false),
    ] {
        let image = Image::from_words(words).expect("a texture");
        assert_eq!(image.is(&target), same, "{words:08x?}");
    }
}

/// GTA VI's T# of its 1920 x 1080 target in 64 KiB colour blocks, read through its DCC keys
/// (word 6 bit 21; the keys' address in words 6 and 7), which follow the target's blocks.
#[test]
fn a_texture_read_through_dcc_keys_is_only_its_target() {
    let words = [
        0xfbf6_1c00,
        0xc380_0000,
        0x010d_c1df,
        0x91b0_0fac,
        0,
        0x0070_0000,
        0x006b_0000,
        0x00fb_f6a3,
    ];
    let image = Image::from_words(words).expect("a texture");
    assert_eq!(image.keys, 0xfb_f6a3_0000);
    let error = image.in_memory().expect_err("compressed in memory");
    assert!(error.contains("DCC keys at 0xfbf6a30000"), "{error}");
    let format = Format::Color {
        data: 10,
        number: 0,
        order: 0,
    };
    let mut layout = Layout {
        width: 1920,
        height: 1080,
        swizzle: 27,
        format,
        htile: image.keys,
        stencil: 0,
        levels: 1,
        level: 0,
    };
    let address = 0xfb_f61c_0000;
    assert!(image.is(&Target { address, layout }));
    layout.htile += 0x1_0000;
    assert!(!image.is(&Target { address, layout }), "other keys");
}

/// GTA VI's run t6: the 3840 x 2160 UNORM target `0x80404000000` sampled through an SRGB T#
/// (format 130) with its DCC keys. The T# reads the target's bits as SRGB; a T# of another
/// data format, or an integer one, is not the target.
#[test]
fn an_srgb_texture_over_a_unorm_target_is_the_target() {
    let words = [
        0x0404_0000,
        0xc820_0008,
        0x021b_c3bf,
        0x91b0_0fac,
        0,
        0x0070_0000,
        0x006b_0000,
        0x0804_05fe,
    ];
    let image = Image::from_words(words).expect("a texture");
    assert_eq!(
        (image.texture.data_format, image.texture.number_format),
        (10, 9)
    );
    let format = Format::Color {
        data: 10,
        number: 0,
        order: 0,
    };
    let layout = Layout {
        width: 3840,
        height: 2160,
        swizzle: 27,
        format,
        htile: 0x804_05fe_0000,
        stencil: 0,
        levels: 1,
        level: 0,
    };
    let address = 0x804_0400_0000;
    assert_eq!(image.keys, layout.htile);
    assert!(image.is(&Target { address, layout }), "SRGB over UNORM");
    let mut other = image;
    // An integer read of the 8_8_8_8 target is its bytes raw; a float read is not.
    other.texture.number_format = 4;
    let target = Target { address, layout };
    assert!(other.is_read(&target, true), "an integer read");
    assert!(!other.is(&target), "a draw's modules sample floats");
    other.texture.number_format = 7;
    assert!(!other.is(&Target { address, layout }), "a float read");
    other.texture.number_format = 9;
    other.texture.data_format = 4;
    assert!(
        !other.is(&Target { address, layout }),
        "another data format"
    );
    // A target is one level and one layer: a T# showing a second held one reads past it.
    let mut words = words;
    (words[3], words[5]) = (words[3] | 1 << 16, words[5] | 1 << 4);
    let levels = Image::from_words(words).expect("two levels");
    assert!(!levels.is(&Target { address, layout }), "two levels");
    words[5] &= !(0xf << 4);
    let clamped = Image::from_words(words).expect("one level held");
    assert!(
        clamped.is(&Target { address, layout }),
        "a view past the held level"
    );
}
