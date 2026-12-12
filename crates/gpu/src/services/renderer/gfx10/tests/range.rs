//! Which depth ranges outside 0 to 1 a draw may test, with no device
//! (`tests/gfx10_depth_range.rs` draws them).

use shader::{BufferShape, FetchedBuffer, IndexSource, Input};

use super::super::depth_log::line;
use super::super::htile::Use;
use super::scene::words::*;
use super::scene::{
    EXPORTING_AT, SIZE, and, build, build_over, colored, rectangle, refused as alone,
};
use crate::model::gfx10::surfaces::Rendered;
use crate::services::renderer::request::Bound;

const DEPTH: u64 = 0x1_8201_0000;
const STENCIL: u64 = 0x1_8301_0000;
const HTILE: u64 = 0x4000_0000;

/// A clear of depth to this value.
fn clear(value: f32) -> Vec<Vec<u32>> {
    let state = [no_color(), clears(value, 0), context(0x200, &[0x777])];
    let surface = depth(DEPTH, STENCIL, SIZE, HTILE);
    vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        surface,
        state.concat(),
    ]
}

/// A draw like the title's: less or equal, no depth write, and depths from -1 to 1 from a clip
/// space of -w to w.
fn tested() -> Vec<Vec<u32>> {
    let state = [context(0x200, &[0x0070_07b2]), context(0x204, &[0])];
    and(
        and(colored(), depth(DEPTH, STENCIL, SIZE, HTILE)),
        state.concat(),
    )
}

/// The reason why `tested`, with more after it, is refused after a clear.
fn reason(more: Vec<u32>, unrestricted: bool) -> String {
    let cleared = build(&clear(0.5)).expect("a clear").expect("pixels");
    let mut rendered = Rendered::default();
    rendered.add(cleared.targets[0]);
    let made = build_over(&and(tested(), more), &rendered, (true, unrestricted));
    made.err()
        .unwrap_or_else(|| "it was not refused".to_owned())
}

#[test]
fn the_titles_range_reaches_the_device_as_it_is_with_clipping_on() {
    let cleared = build(&clear(0.5)).expect("a clear").expect("pixels");
    let mut rendered = Rendered::default();
    rendered.add(cleared.targets[0]);
    let made = build_over(&tested(), &rendered, (true, true)).expect("a request");
    let made = made.expect("pixels");
    let (view, raster) = (made.request.viewport, made.request.raster);
    assert_eq!((view.min_depth, view.max_depth), (-1.0, 1.0));
    assert!(raster.depth_minus_one_to_one && !raster.clip_disabled);
    assert_eq!(raster.depth_clamp, Some([0, 1f32.to_bits()]));
    // Clipping off, or near and far clipping off together (GTA VI's 0xc080000): no depth clip.
    for clip in [1 << 16, 0xc08_0000] {
        let off = and(tested(), context(0x204, &[clip]));
        let unclipped = build_over(&off, &rendered, (true, true)).expect("a request");
        assert!(
            unclipped.expect("pixels").request.raster.clip_disabled,
            "{clip:#x}"
        );
    }
    // GTA VI's rasterization: polygon mode with filled triangles both ways, kept together.
    let filled = and(tested(), context(0x205, &[0x100_0248]));
    let drawn = build_over(&filled, &rendered, (true, true)).expect("a request");
    assert!(drawn.is_some());
    let lines = reason(context(0x205, &[0x148]), true);
    assert!(lines.contains("other than filled triangles"), "{lines}");
    assert!(matches!(made.htile, Some(Use::Tests(_))));
    // Without a depth surface, the range is held to 0 to 1.
    let untested = and(tested(), context(0x200, &[0x0070_07b0]));
    let made = build(&untested).expect("a request").expect("pixels");
    let (view, raster) = (made.request.viewport, made.request.raster);
    assert_eq!((view.min_depth, view.max_depth), (0.0, 1.0));
    assert_eq!(raster.depth_clamp, None);
    // A clear, and an ordinary test: they have the viewport's clamp, on any device.
    assert_eq!(cleared.request.raster.depth_clamp, None);
    let ordinary = and(tested(), context(0x204, &[1 << 19]));
    for unrestricted in [false, true] {
        let made = build_over(&ordinary, &rendered, (true, unrestricted));
        let made = made.expect("a request").expect("pixels");
        let (view, raster) = (made.request.viewport, made.request.raster);
        assert_eq!((view.min_depth, view.max_depth), (0.0, 1.0));
        assert_eq!(raster.depth_clamp, None);
    }
}

/// The log's line has the z of all the draw's vertices, or says that it isn't known. Only a
/// load of three or four floats can be a position.
#[test]
fn the_draw_log_has_a_line_for_the_draws_z() {
    let cleared = build(&clear(0.5)).expect("a clear").expect("pixels");
    let mut rendered = Rendered::default();
    rendered.add(cleared.targets[0]);
    let made = build_over(&tested(), &rendered, (true, true)).expect("a request");
    let mut made = made.expect("pixels");
    let unknown = "vertex z of the draw above: z isn't known: no load has three or four floats";
    assert_eq!(line(&made.request, &made.fetched), unknown);
    let load = |format: u32| {
        let descriptor = [0x1000, 12 << 16, 100, 0x3ac | format << 12];
        let input = Input::VertexId;
        FetchedBuffer {
            shape: BufferShape::of(descriptor).expect("a buffer"),
            descriptor,
            offset: 0,
            scalar_offset: 0,
            index: Some(IndexSource { input, base: 0 }),
        }
    };
    let positions = [9f32, 9.0, 0.5, 9.0, 9.0, -0.25, 9.0, 9.0, 1.0];
    let bytes: Vec<u8> = positions.into_iter().flat_map(f32::to_le_bytes).collect();
    made.request
        .vertex
        .bound
        .push((7, Bound::Storage(bytes.into())));
    // 8_8_8_8 and 32_32 can't hold a position.
    made.fetched = vec![(5, load(56)), (6, load(64)), (7, load(74))];
    let found = line(&made.request, &made.fetched);
    let wanted = "above: binding 7: 3 vertices, z from -0.25 to 1.0, 0 NaN, 0 not bound";
    assert!(found.ends_with(wanted), "{found}");
}

#[test]
fn a_device_without_both_extensions_refuses_it() {
    for more in [Vec::new(), context(0x200, &[0x0070_07f6])] {
        let reason = reason(more, false);
        let named = "depths from -1 to 1, on a device without both \
                     VK_EXT_depth_range_unrestricted and VK_EXT_depth_clamp_control";
        assert!(reason.contains(named), "{reason}");
    }
}

#[test]
fn every_compare_and_depth_write_has_the_titles_clamp() {
    let cleared = build(&clear(0.5)).expect("a clear").expect("pixels");
    let mut rendered = Rendered::default();
    rendered.add(cleared.targets[0]);
    for (compare, write) in (0..8).flat_map(|it| [(it, false), (it, true)]) {
        let control = 0x0070_0782 | compare << 4 | u32::from(write) << 2;
        let packets = and(tested(), context(0x200, &[control]));
        let made = build_over(&packets, &rendered, (true, true));
        let request = made.expect("a request").expect("pixels").request;
        let test = request.depth_test;
        let found = (test.test, test.write, test.compare);
        assert_eq!(found, (true, write, compare));
        assert_eq!(request.raster.depth_clamp, Some([0, 1f32.to_bits()]));
    }
}

/// With a depth write too. An ordinary test may use one.
#[test]
fn a_surface_without_htile_is_refused() {
    let surface = depth(DEPTH, STENCIL, SIZE, 0);
    let cleared = build(&and(clear(0.5), surface.clone())).expect("a clear");
    let mut rendered = Rendered::default();
    rendered.add(cleared.expect("pixels").targets[0]);
    let on_it = and(tested(), surface);
    for control in [0x0070_07b2, 0x0070_07f6] {
        let packets = and(on_it.clone(), context(0x200, &[control]));
        let reason = build_over(&packets, &rendered, (true, true)).err();
        let reason = reason.expect("refused");
        assert!(reason.contains("a surface without HTILE"), "{reason}");
    }
    let ordinary = and(on_it, context(0x204, &[1 << 19]));
    assert!(build_over(&ordinary, &rendered, (true, true)).is_ok());
}

/// Every other range, also -1 to 1 from a clip space of 0 to w.
#[test]
fn only_this_range_is_allowed() {
    let depths = |scale: f32, offset: f32| context(0x113, &[scale, offset].map(f32::to_bits));
    let from_zero = [context(0x204, &[1 << 19]), depths(2.0, -1.0)].concat();
    for (more, named) in [
        (depths(2.0, 1.0), "from -1 to 3"),
        (depths(0.5, 0.0), "from -0.5 to 0.5"),
        (depths(-1.0, 0.0), "from 1 to -1"),
        (depths(f32::MAX, -f32::MAX), "from -inf to 0"),
        (from_zero, "from -1 to 1"),
    ] {
        let reason = reason(more, true);
        assert!(reason.contains(named), "{named}: {reason}");
        assert!(reason.contains("0x204 is"), "{reason}");
    }
}

/// Anything else that could change a depth, the clamp or the clipping, or that could show the
/// depth to a program.
#[test]
fn what_could_change_or_show_the_depth_is_refused() {
    let exporting = pixel(EXPORTING_AT, 4, 4, &[]);
    for (more, named) in [
        (context(0x1b3, &[0x402, 0x402]), "0x1b3 is 0x402"),
        (context(0x1c4, &[1]), "a depth export"),
        (context(0x203, &[0x11]), "0x203"),
        (exporting, "a depth export without the program's Z format"),
        (context(0x3, &[1 << 16]), "0x3"),
        (context(0xb4, &[(-1f32).to_bits()]), "the least depth"),
        (context(0xb5, &[2f32.to_bits()]), "the greatest depth"),
    ] {
        let reason = reason(more, true);
        assert!(reason.contains(named), "{named}: {reason}");
    }
    // Near or far clipping off alone (26 or 27), among the rest; clipping off (16) is taken.
    for bit in (0..32).filter(|bit| ![16, 19].contains(bit)) {
        let reason = reason(context(0x204, &[1 << bit]), true);
        assert!(reason.contains("0x204"), "{bit}: {reason}");
    }
    // Depth bias for one face of two drawn (`bias.rs` takes it on both), and for lines and
    // points.
    for bit in [11, 12, 13] {
        let reason = reason(context(0x205, &[1 << bit]), true);
        assert!(reason.contains("0x205"), "{bit}: {reason}");
    }
}

#[test]
fn a_clear_to_a_depth_outside_0_to_1_is_refused() {
    let largest = [f32::NEG_INFINITY, -f32::MIN_POSITIVE, 1.0 + f32::EPSILON];
    for value in largest.into_iter().chain([f32::INFINITY, f32::NAN]) {
        alone(&clear(value), &["a depth clear to"]);
    }
}
