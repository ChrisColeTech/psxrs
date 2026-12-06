#![allow(clippy::expect_used)]

//! A colour target's memory as the console lays it out, for putting its texels there when the
//! memory is used again (`model::gfx10::surfaces`, `memory.rs`).

use gpu::model::gfx10::surfaces::{
    COLOR_BLOCKS, DEPTH_BLOCKS, Format, LINEAR, Layout, Rendered, Target,
};

const AT: u64 = 0x10_6048_0000;
const KEYS: u64 = 0x10_6100_0000;
const DEPTH: u64 = 0x10_6200_0000;

fn color(size: (u32, u32), swizzle: u32, data: u32) -> Target {
    let format = Format::Color {
        data,
        number: 0,
        order: if data == 1 { 3 } else { 0 },
    };
    Target {
        address: AT,
        layout: Layout {
            width: size.0,
            height: size.1,
            swizzle,
            format,
            htile: 0,
            stencil: 0,
            levels: 1,
            level: 0,
        },
    }
}

/// The surface's bytes are the memory the target covers, first byte to last: 64 KiB render
/// blocks of 128 x 128 four-byte texels or 256 x 256 one-byte ones, or whole 256-byte rows.
#[test]
fn a_targets_surface_is_the_memory_it_covers() {
    for (target, bytes) in [
        (color((1920, 1080), COLOR_BLOCKS, 10), 15 * 9 * 0x1_0000),
        (color((3840, 2160), COLOR_BLOCKS, 1), 15 * 9 * 0x1_0000),
        (color((100, 3), LINEAR, 10), 512 * 3),
        (color((100, 3), LINEAR, 1), 256 * 3),
    ] {
        let surface = target.surface().expect("a surface");
        let layout = surface.layout().expect("a layout");
        assert_eq!(layout.bytes, bytes, "{target:?}");
        let mut rendered = Rendered::default();
        rendered.add(target);
        assert!(
            rendered.check_memory(AT + bytes - 1, 1).is_err(),
            "{target:?}"
        );
        assert_eq!(rendered.check_memory(AT + bytes, 1), Ok(()), "{target:?}");
    }
}

/// Texels go where the render equations put them (`model/tiling/equations.rs`, mode 27,
/// four-byte texels): x0 is bit 2, y0 bit 4, x3 and y3 both bit 8, y3 also bit 12, and the
/// next 128 texels across are the next block.
#[test]
fn texels_are_put_in_render_blocks() {
    let surface = color((256, 128), COLOR_BLOCKS, 10)
        .surface()
        .expect("a surface");
    let layout = surface.layout().expect("a layout");
    let texels: Vec<u8> = (0..256 * 128u32).flat_map(u32::to_le_bytes).collect();
    let mut raw = vec![0; layout.bytes as usize];
    surface
        .write_level(&mut raw, &layout.levels[0], 0, &texels)
        .expect("written");
    let at = |offset: usize| u32::from_le_bytes(raw[offset..offset + 4].try_into().expect("4"));
    for ((x, y), offset) in [
        ((1, 0), 4),
        ((0, 1), 16),
        ((8, 0), 0x100),
        ((0, 8), 0x1100),
        ((8, 8), 0x1000),
        ((128, 0), 0x1_0000),
    ] {
        assert_eq!(at(offset), y * 256 + x, "({x}, {y})");
    }
    let back = surface
        .read_level(&raw, &layout.levels[0], 0)
        .expect("read");
    assert_eq!(back, texels);
}

/// A depth target and other swizzle modes are refused by name.
#[test]
fn only_colour_targets_in_their_two_layouts_are_put_in_memory() {
    let mut depth = color((64, 64), DEPTH_BLOCKS, 10);
    depth.layout.format = Format::Depth(3);
    let error = depth.surface().expect_err("refused").to_string();
    assert!(error.contains("depth target"), "{error}");
    let error = color((64, 64), 9, 10).surface().expect_err("refused");
    assert!(error.to_string().contains("swizzle mode 9"), "{error}");
}

/// A use of a colour target's texels or keys finds it, a depth target's does not; once
/// forgotten, its memory may be used.
#[test]
fn a_colour_target_is_found_by_its_memory_and_forgotten() {
    let mut target = color((1920, 1080), COLOR_BLOCKS, 10);
    target.layout.htile = KEYS;
    assert_eq!(target.keys(), Some((KEYS, 4 * 3 * 0x1000)));
    assert_eq!(color((64, 64), LINEAR, 10).keys(), None);
    let mut depth = color((64, 64), DEPTH_BLOCKS, 10);
    (depth.address, depth.layout.format) = (DEPTH, Format::Depth(3));
    let mut rendered = Rendered::default();
    rendered.add(target);
    rendered.add(depth);
    assert_eq!(rendered.color_in(AT + 0x100, 4), Some(target));
    assert_eq!(rendered.color_in(KEYS + 0x10, 4), Some(target));
    assert_eq!(rendered.color_in(DEPTH, 4), None);
    rendered.forget(AT);
    assert_eq!(rendered.check_memory(AT, 0xf00), Ok(()));
    assert_eq!(rendered.check_memory(KEYS, 4), Ok(()));
    assert!(
        rendered.check_memory(DEPTH, 4).is_err(),
        "depth is still refused"
    );
}
