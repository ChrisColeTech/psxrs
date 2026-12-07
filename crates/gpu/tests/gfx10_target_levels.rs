#![allow(clippy::expect_used)]

//! Render targets with levels (`model::gfx10::surfaces`, `levels.rs`): where each level's
//! texels and compression data are, which memory a drawn level covers, and a T# of them.

use gpu::model::gfx10::descriptors::Image;
use gpu::model::gfx10::surfaces::{COLOR_BLOCKS, DEPTH_BLOCKS, Format, Layout, Rendered, Target};

const AT: u64 = 0xfb_d036_0000;
const KEYS: u64 = 0xfb_d500_0000;
const DEPTH: u64 = 0xfb_c2da_0000;
const STENCIL: u64 = 0xfb_c3da_0000;
const HTILE: u64 = 0xfb_c41a_0000;
const COLOR: Format = Format::Color {
    data: 10,
    number: 6,
    order: 0,
};

/// GTA VI's m9 target: 2048 x 2048 `8_8_8_8` sRGB in colour blocks with DCC, 12 levels.
fn atlas(level: u32) -> Target {
    let layout = Layout {
        width: 2048,
        height: 2048,
        swizzle: COLOR_BLOCKS,
        format: COLOR,
        htile: KEYS,
        stencil: 0,
        levels: 12,
        level,
    };
    Target {
        address: AT,
        layout,
    }
}

/// Four-byte texels in 64 KiB blocks (128 x 128): levels 5 on (64 x 64 and less) share the
/// tail's block, which comes first; then level 4 (one block), 3 (4), 2 (16), 1 (64), 0 (256).
#[test]
fn each_level_has_its_place_in_the_chain() {
    let block = 0x1_0000;
    let places = [
        (0, (0x56 * block, 256 * block)),
        (1, (0x16 * block, 64 * block)),
        (2, (6 * block, 16 * block)),
        (3, (2 * block, 4 * block)),
        (4, (block, block)),
        (5, (0, block)),
        (11, (0, block)),
    ];
    for (level, (offset, bytes)) in places {
        assert_eq!(atlas(level).level_texels(), (AT + offset, bytes), "{level}");
    }
    assert_eq!(atlas(3).layout.drawn(), (256, 256));
    assert_eq!(atlas(11).layout.drawn(), (1, 1));
}

/// AnyPS5 `DccMipKeyOffset`: the tail's 4 KiB first, then levels 4 to 0, 4 KiB for each
/// 512 x 512 of a level or part of it.
#[test]
fn each_level_has_its_dcc_keys() {
    let keys = [
        (0, (0x8000, 0x1_0000)),
        (1, (0x4000, 0x4000)),
        (2, (0x3000, 0x1000)),
        (3, (0x2000, 0x1000)),
        (4, (0x1000, 0x1000)),
        (7, (0, 0x1000)),
    ];
    for (level, (offset, bytes)) in keys {
        let found = atlas(level).level_metadata(level);
        assert_eq!(found, Some((KEYS + offset, bytes)), "{level}");
        assert_eq!(atlas(0).layout.metadata(level), (offset, bytes), "{level}");
    }
    assert_eq!(atlas(0).layout.htile_bytes(), 0x1_8000);
    assert_eq!(atlas(0).level_metadata(12), None, "past the last");
    assert_eq!(atlas(0).levels_in(KEYS + 0x2800, 0x1000), vec![2, 3]);
    let tail: Vec<u32> = (5..12).collect();
    assert_eq!(atlas(0).levels_in(KEYS, 1), tail);
}

/// A drawn level covers its own texels and keys; the levels nothing drew into are memory.
#[test]
fn a_drawn_level_covers_only_its_memory() {
    let mut rendered = Rendered::default();
    let level = atlas(3);
    assert_eq!(rendered.check(&level), Ok(true));
    rendered.add(level);
    assert_eq!(rendered.check(&level), Ok(false), "as it was");
    assert_eq!(rendered.check(&atlas(0)), Ok(true), "another level is new");
    let (texels, bytes) = level.level_texels();
    assert!(rendered.check_memory(texels, 1).is_err());
    assert!(rendered.check_memory(texels + bytes - 1, 1).is_err());
    assert!(rendered.check_memory(texels + bytes, 1).is_ok(), "level 2");
    assert!(rendered.check_memory(AT, 1).is_ok(), "the tail");
    assert!(rendered.check_memory(KEYS + 0x2000, 1).is_err(), "its keys");
    assert!(
        rendered.check_memory(KEYS + 0x8000, 1).is_ok(),
        "level 0's keys"
    );
    rendered.add(atlas(0));
    assert_eq!(rendered.drawn_levels(AT), vec![3, 0]);
    let mut other = atlas(1);
    other.layout.height = 1024;
    let error = rendered.check(&other).expect_err("another surface");
    assert!(error.contains("it was drawn into as"), "{error}");
    assert!(!atlas(0).shows(2048, 2048, false), "a chain is never shown");
}

#[test]
fn levels_that_cant_be_laid_out_are_refused() {
    let past = atlas(12).layout.check_levels().expect_err("past the last");
    assert!(
        past.to_string()
            .contains("level 12 of a surface of 12 levels")
    );
    let mut linear = atlas(0).layout;
    linear.swizzle = 0;
    assert!(linear.check_levels().is_err(), "linear");
    assert!(
        atlas(11).layout.check_levels().is_ok(),
        "colour in the tail"
    );
}

/// A 2048 x 2048 depth surface with stencil, 4 levels: no level is in a tail (a stencil
/// block is 256 x 256), and HTILE has 32 KiB for each 1024 x 512, level 0's last.
#[test]
fn a_depth_surface_s_levels_have_their_htile_and_stencil() {
    let surface = |level| Target {
        address: DEPTH,
        layout: Layout {
            width: 2048,
            height: 2048,
            swizzle: DEPTH_BLOCKS,
            format: Format::Depth(3),
            htile: HTILE,
            stencil: STENCIL,
            levels: 4,
            level,
        },
    };
    let htile = [
        (0, 0x2_0000, 0x4_0000),
        (1, 0x1_0000, 0x1_0000),
        (3, 0, 0x8000),
    ];
    for (level, offset, bytes) in htile {
        assert_eq!(
            surface(level).htile(),
            Some((HTILE + offset, bytes)),
            "{level}"
        );
    }
    assert_eq!(surface(0).layout.htile_bytes(), 0x6_0000);
    // Stencil blocks of 256 x 256: level 3 (256) one, 2 four, 1 sixteen, 0 sixty-four.
    let block = 0x1_0000;
    assert_eq!(
        surface(1).stencil_plane(),
        Some((STENCIL + 5 * block, 16 * block))
    );
    assert!(surface(3).layout.check_levels().is_ok());
    let mut tail = surface(4).layout;
    tail.levels = 8;
    let error = tail.check_levels().expect_err("stencil in the tail");
    assert!(error.to_string().contains("mip tail"), "{error}");
}

/// p12: a dispatch read the stencil plane of GTA VI's depth target through a buffer. Once its
/// texels are in memory (`renderer/gfx10/stencil_back.rs`) that plane's memory holds what was
/// drawn, until the next draw into the target; the depth plane and the HTILE never do.
#[test]
fn a_stencil_plane_in_memory_holds_what_was_drawn() {
    let target = Target {
        address: DEPTH,
        layout: Layout {
            width: 2048,
            height: 2048,
            swizzle: DEPTH_BLOCKS,
            format: Format::Depth(3),
            htile: HTILE,
            stencil: STENCIL,
            levels: 1,
            level: 0,
        },
    };
    let mut rendered = Rendered::default();
    rendered.add(target);
    let plane = (STENCIL, 0x40_0000);
    assert!(rendered.check_memory(plane.0, plane.1).is_err(), "not yet");
    assert_eq!(rendered.stencil_in(plane.0, plane.1), Some(target));
    assert_eq!(
        rendered.stencil_in(DEPTH, 0x1000),
        None,
        "the depth plane isn't it"
    );
    rendered.stencil_synced(DEPTH);
    assert_eq!(rendered.stencil_in(plane.0, plane.1), None);
    assert!(rendered.check_memory(plane.0, plane.1).is_ok(), "in memory");
    assert!(
        rendered.check_memory(DEPTH, 0x1000).is_err(),
        "the depth plane"
    );
    assert!(rendered.check_memory(HTILE, 0x1000).is_err(), "the HTILE");
    assert!(
        rendered.check_memory(plane.0 - 0x1000, 0x2000).is_err(),
        "past the plane"
    );
    rendered.add(target);
    assert!(
        rendered.check_memory(plane.0, plane.1).is_err(),
        "drawn into again"
    );
    assert_eq!(rendered.stencil_in(plane.0, plane.1), Some(target));
}

/// A T# of the whole chain is the target; one holding one level over it is not.
#[test]
fn a_texture_of_a_target_s_levels_is_it() {
    let words = [
        (AT >> 8) as u32,
        // Format 130, `8_8_8_8` sRGB; the width's low bits.
        0x0820_0000 | 0xc000_0000 | (AT >> 40) as u32,
        0x01ff_c1ff,
        0x91b0_0fac | 11 << 16,
        0,
        11 << 4,
        0,
        0,
    ];
    let image = Image::from_words(words).expect("a texture");
    assert_eq!(image.texture.levels, 12);
    assert!(image.is(&atlas(3)), "every level");
    let mut one = words;
    (one[3], one[5]) = (one[3] & !(0xf << 16), 0);
    let one = Image::from_words(one).expect("one level");
    assert!(!one.is(&atlas(3)), "one level over twelve");
}
