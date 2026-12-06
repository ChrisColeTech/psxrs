#![allow(clippy::expect_used)]

//! Which memory belongs to a PS5 render target that has been drawn into.

use gpu::model::gfx10::surfaces::{
    COLOR_BLOCKS, DEPTH_BLOCKS, Format, LINEAR, Layout, Rendered, Target,
};

const LINEAR_AT: u64 = 0x8_8699_0400;
const DISPLAY: u64 = 0x8_8101_0000;
const DEPTH: u64 = 0x8_8189_0000;
const STENCIL: u64 = 0x8_8211_0000;

fn color(address: u64, size: (u32, u32), swizzle: u32, order: u32) -> Target {
    let (data, number) = (10, 0);
    Target {
        address,
        layout: Layout {
            width: size.0,
            height: size.1,
            swizzle,
            format: Format::Color {
                data,
                number,
                order,
            },
            htile: 0,
            stencil: 0,
            levels: 1,
            level: 0,
        },
    }
}

fn depth(htile: u64) -> Target {
    let mut target = color(DEPTH, (1920, 1080), DEPTH_BLOCKS, 0);
    target.layout.format = Format::Depth(3);
    (target.layout.htile, target.layout.stencil) = (htile, STENCIL);
    target
}

/// Addresses and sizes of the kind a 1920 x 1080 frame has: none of them overlap, and each
/// one's memory ends where its blocks or rows do.
#[test]
fn a_targets_memory_is_refused_from_its_first_byte_to_its_last() {
    let mut rendered = Rendered::default();
    for target in [
        color(LINEAR_AT, (3840, 2160), LINEAR, 0),
        color(DISPLAY, (1920, 1080), COLOR_BLOCKS, 1),
        depth(0),
    ] {
        assert_eq!(rendered.check(&target), Ok(true), "new");
        rendered.add(target);
        assert_eq!(rendered.check(&target), Ok(false), "as it was");
    }
    let blocks = 15 * 9 * 0x1_0000;
    // A stencil texel is one byte, so its blocks are 256 x 256.
    let stencil_blocks = 8 * 5 * 0x1_0000;
    for (start, bytes) in [
        (LINEAR_AT, 3840 * 4 * 2160),
        (DISPLAY, blocks),
        (DEPTH, blocks),
        (STENCIL, stencil_blocks),
    ] {
        for (address, refused) in [
            (start - 1, false),
            (start, true),
            (start + bytes - 1, true),
            (start + bytes, false),
        ] {
            let checked = rendered.check_memory(address, 1);
            assert_eq!(checked.is_err(), refused, "{address:#x}: {checked:?}");
        }
        assert!(rendered.check_memory(start - 8, 9).is_err(), "across");
        assert!(rendered.check_memory(start, 0).is_ok(), "no bytes");
    }
}

/// HTILE is the surface's memory too: 32 KiB for each 1024 x 512 texels, or part of them.
#[test]
fn a_surfaces_htile_is_refused_from_its_first_byte_to_its_last() {
    let htile = 0x8_8893_8000;
    let mut rendered = Rendered::default();
    let surface = depth(htile);
    let bytes = 2 * 3 * 0x8000;
    assert_eq!(surface.htile(), Some((htile, bytes)));
    assert_eq!(depth(0).htile(), None);
    rendered.add(surface);
    for (address, refused) in [
        (htile - 1, false),
        (htile, true),
        (htile + bytes - 1, true),
        (htile + bytes, false),
    ] {
        let checked = rendered.check_memory(address, 1);
        assert_eq!(checked.is_err(), refused, "{address:#x}: {checked:?}");
    }
    let inside = color(htile + 0x1_0000, (64, 64), LINEAR, 0);
    let error = rendered.check(&inside).expect_err("a target in the HTILE");
    assert!(error.contains("overlaps"), "{error}");
}

#[test]
fn another_layout_or_a_partial_overlap_is_refused() {
    let mut rendered = Rendered::default();
    let display = color(DISPLAY, (1920, 1080), COLOR_BLOCKS, 1);
    rendered.add(display);
    rendered.add(depth(0));
    let mut smaller = display;
    smaller.layout.height = 720;
    let swapped = color(DISPLAY, (1920, 1080), COLOR_BLOCKS, 0);
    let linear = color(DISPLAY, (1920, 1080), LINEAR, 1);
    for target in [smaller, swapped, linear, depth(0x8_8000_0000)] {
        let error = rendered.check(&target).expect_err("another layout");
        assert!(error.contains("it was drawn into as"), "{error}");
    }
    for address in [DISPLAY + 0x1_0000, STENCIL + 0x1_0000] {
        let inside = color(address, (128, 128), COLOR_BLOCKS, 1);
        let error = rendered.check(&inside).expect_err("inside another");
        assert!(error.contains("overlaps"), "{error}");
    }
}

/// A display buffer shows a target only if it's exactly that target. One that merely shares
/// memory with it is never taken as memory.
#[test]
fn a_display_buffer_is_a_whole_target_or_shares_nothing_with_one() {
    let mut rendered = Rendered::default();
    rendered.add(color(DISPLAY, (1920, 1080), COLOR_BLOCKS, 1));
    let target = rendered.at(DISPLAY).expect("a target");
    assert!(target.shows(1920, 1080, true));
    assert!(!target.shows(1920, 1079, true), "another size");
    // A display buffer of red-first bytes (GTA VI's) shows a red-first target, and only that.
    assert!(!target.shows(1920, 1080, false), "another byte order");
    let red_first = color(DISPLAY, (1920, 1080), COLOR_BLOCKS, 0);
    assert!(red_first.shows(1920, 1080, false));
    for other in [red_first, color(DISPLAY, (1920, 1080), LINEAR, 1), depth(0)] {
        assert!(!other.shows(1920, 1080, true), "{other:?}");
    }
    let next = DISPLAY + 15 * 9 * 0x1_0000;
    assert!(rendered.at(next).is_none());
    assert!(rendered.check_display(next, 1920, 1080).is_ok());
    let before = DISPLAY - 0x1_0000;
    assert!(rendered.check_display(before, 128, 128).is_ok());
    assert!(rendered.check_display(before, 129, 128).is_err(), "shared");
}
