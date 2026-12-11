#![allow(clippy::expect_used)]

//! Colour and depth targets with levels, as their registers give them: the drawn level's size
//! is the draw's, the request names the level, and what can't be laid out is refused by name.
//! With no device.

use super::super::build::scene::words::*;
use super::super::build::scene::{SIZE, SOLID_AT, TARGET, and, build, rectangle, refused};

const KEYS: u64 = 0x2_0000_0000;
const DEPTH: u64 = 0x3_0000_0000;
const STENCIL: u64 = 0x3_1000_0000;

/// GTA VI's m9 draw: level 3 of a 2048 x 2048 `8_8_8_8` target of `levels` with DCC keys, in
/// the view `view` and the surface word `surface`.
fn into_level(levels: u32, view: u32, surface: u32) -> Vec<Vec<u32>> {
    let size = (2047 << 14 | 2047) | (levels - 1) << 28;
    let draw = vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        pixel(SOLID_AT, 2, 4, &[0; 4]),
        color(TARGET, (2048, 2048), 27, 0),
        context(0x31c, &[0x1000_8028]),
        context(0x325, &[(KEYS >> 8) as u32]),
        context(0x3a8, &[(KEYS >> 40) as u32]),
        context(0x3b0, &[size]),
        context(0x31b, &[view]),
    ];
    and(draw, context(0x3b8, &[surface]))
}

/// The surface word of `color`: a 2D target in colour blocks, its DCC keys pipe aligned.
const SURFACE: u32 = 0x4dc0_0000 | 27 << 14;

#[test]
fn a_draw_into_a_level_covers_that_level_and_names_it() {
    let made = build(&into_level(12, 3 << 26, SURFACE))
        .expect("built")
        .expect("pixels");
    let color = made.request.color_target().expect("a colour target");
    assert_eq!((color.width, color.height), (2048, 2048), "level 0's size");
    assert_eq!((color.levels, color.level), (12, 3));
    let layout = made.targets[0].layout;
    assert_eq!(
        (layout.levels, layout.level, layout.drawn()),
        (12, 3, (256, 256))
    );
    // The keys: the tail's block, level 4's, then level 3's (AnyPS5 `DccMipKeyOffset`).
    assert_eq!(
        made.targets[0].level_metadata(3),
        Some((KEYS + 0x2000, 0x1000))
    );
    // Level 0, the same view as before: one level.
    let made = build(&into_level(1, 0, SURFACE))
        .expect("built")
        .expect("one");
    assert_eq!(
        made.request.color_target().map(|it| (it.levels, it.level)),
        Some((1, 0))
    );
}

#[test]
fn levels_that_cant_be_laid_out_are_refused_by_name() {
    refused(
        &into_level(12, 12 << 26, SURFACE),
        &["level 12 of a surface of 12 levels"],
    );
    refused(&into_level(12, 3 << 26 | 1, SURFACE), &["0x31b"]);
    let unaligned = SURFACE & !(1 << 30);
    refused(&into_level(12, 3 << 26, unaligned), &["not pipe aligned"]);
    let mut linear = into_level(12, 0, SURFACE & !(0x1f << 14));
    linear.push(context(0x31c, &[0x8028]));
    refused(&linear, &["12 levels in swizzle mode 0"]);
}

/// A 2048 x 2048 depth and stencil surface of `levels`, drawn at `level` by a clear.
fn depth_level(levels: u32, level: u32) -> Vec<Vec<u32>> {
    let draw = vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        pixel(SOLID_AT, 2, 4, &[0; 4]),
        color(TARGET, SIZE, 27, 0),
        depth(DEPTH, STENCIL, (2048, 2048), 0),
        clears(1.0, 0),
        context(0x10, &[0x8000_0183 | (levels - 1) << 16]),
    ];
    and(draw, context(0x2, &[level << 26]))
}

#[test]
fn a_depth_surface_draws_one_of_its_levels_never_one_in_the_tail() {
    let made = build(&depth_level(4, 1)).expect("built").expect("pixels");
    let depth = made.request.depth.expect("a depth target").target;
    assert_eq!((depth.width, depth.levels, depth.level), (2048, 4, 1));
    assert_eq!(made.targets[1].layout.drawn(), (1024, 1024));
    // One level: the view's level is not read (AnyPS5 `State.cpp:495`).
    let made = build(&depth_level(1, 3)).expect("built").expect("one");
    let depth = made.request.depth.expect("a depth target").target;
    assert_eq!((depth.levels, depth.level), (1, 0));
    // A stencil texel's 64 KiB block is 256 x 256: its tail starts at 128 x 128 (level 4).
    refused(&depth_level(8, 4), &["drawing level 4", "mip tail"]);
    assert!(build(&depth_level(8, 3)).is_ok());
}

/// GTA VI's slot-4 target (p26diag): 16_16 float with DCC keys is drawn (four-byte texels, as
/// the keys are sized for); another format with DCC stays refused.
#[test]
fn a_16_16_float_target_with_dcc_keys_is_drawn() {
    let with = |info: u32| and(into_level(1, 0, SURFACE), context(0x31c, &[info]));
    let made = build(&with(0x1004_0714)).expect("built").expect("pixels");
    let color = made.request.color_target().expect("a colour target");
    assert_eq!(color.format, ash::vk::Format::R16G16_SFLOAT);
    let keys = made.targets[0].level_metadata(0).expect("keys");
    assert_eq!(keys.0, KEYS, "the keys are the target's");
    // 32_32 float: eight-byte texels, so a key block (4 KiB) covers 512 x 256, and a 2048 x 2048
    // target has 32 of them where four-byte texels have 16.
    let pairs = build(&with(0x1004_072c)).expect("built").expect("pixels");
    assert_eq!(pairs.targets[0].level_metadata(0), Some((KEYS, 0x2_0000)));
    assert_eq!(made.targets[0].level_metadata(0), Some((KEYS, 0x1_0000)));
    refused(&with(0x1004_0710), &["format 4", "with DCC"]);
    refused(&with(0x1000_8014), &["format 5, number type 0", "with DCC"]);
}
