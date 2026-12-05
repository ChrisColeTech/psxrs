#![allow(clippy::expect_used)]

//! An indexed, textured PS5 draw like the title's, on physical device 1. Opt-in:
//! `PSXRS_VULKAN=1`. Its programs fetch vertices and sample a render target, its vertices end
//! where guest memory does, and every pixel of the flipped frame is compared.

#[path = "support/gfx10_textured.rs"]
mod textured;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use textured::{indexed, prepare, state, texture};
use title::{ATTRIBUTE, FREE, SIDE, Title, display, flip, rectangle};
use words::{color, config, context, draw, packet, pixel, rectangles};

const IDENTITY: u32 = 0xfac;
/// Red reads the third channel and blue the first: the selects 6, 5, 4, 7.
const SWAPPED: u32 = 6 | 5 << 3 | 4 << 6 | 7 << 9;
const SIZE: (u32, u32) = (SIDE, SIDE);

/// Draws attribute 0's x in red and its y in green into the linear target at `FREE`. The
/// attribute is 0 at the left and the bottom, and the target's first row is its top.
fn pattern(title: &Title, order: u32) {
    let frame = [
        rectangles(SIDE, SIDE),
        rectangle(-1.0, 0.0),
        pixel(ATTRIBUTE, 3, 9, &[]),
        context(0x191, &[0]),
        // The state lasts from one buffer to the next.
        config(0x24a, 0),
        color(FREE, SIZE, 0, order),
        draw(3),
    ];
    assert_eq!(title.submit(&frame), Ok(0));
}

fn textured(texture: [u32; 8]) -> Vec<Vec<u32>> {
    let state = state(texture);
    let blend = context(0x1e0, &[0x2504_0504]);
    let base = rectangles(SIDE, SIDE);
    vec![base, state, display(), blend, indexed(), flip()]
}

/// The linear target is sampled, whole, into the display buffer, whose texels are blue first.
/// Each channel must land in its place: with the identity selects, with swapped ones, and from
/// a target that is blue first itself, whose first channel in memory is blue.
#[test]
fn a_linear_target_is_sampled_into_the_display_buffer() {
    for (order, selects, red_first) in [
        (0, IDENTITY, true),
        (0, SWAPPED, false),
        (1, IDENTITY, false),
        (1, SWAPPED, true),
    ] {
        let Some(title) = Title::new() else { return };
        prepare(&title);
        pattern(&title, order);
        let frame = textured(texture(FREE, SIZE, selects, 0));
        assert_eq!(title.submit(&frame), Ok(0), "order {order}");
        for (index, texel) in (0..).zip(title.frame()) {
            let (x, y) = (index % SIDE, index / SIDE);
            let unit = |at: u32| ((f64::from(2 * at + 1) / 256.0) * 255.0).round() as u8;
            let (first, green) = (unit(x), unit(SIDE - 1 - y));
            let [red, blue] = if red_first { [first, 0] } else { [0, first] };
            let wanted = [red, green, blue, 255];
            assert_eq!(texel, wanted, "({x}, {y}), order {order}, {selects:#x}");
        }
    }
}

/// A texture that shares memory with a target and isn't exactly that target is refused, even
/// if its memory could be read: more levels than the target, an integer read, half of it, or
/// another swizzle mode. So is memory in a target, for any other use inside a draw.
#[test]
fn a_texture_that_is_not_a_whole_target_stops_by_name() {
    let Some(title) = Title::new() else { return };
    prepare(&title);
    let whole = texture(FREE, SIZE, IDENTITY, 0);
    pattern(&title, 0);
    let mut levels = whole;
    // Two levels shown, and two held (`MAX_MIP`): a view past the held ones ends there.
    (levels[3], levels[5]) = (levels[3] | 1 << 16, levels[5] | 1 << 4);
    // 8_8_8_8 UINT (format 60): an integer read of the unorm target.
    let mut integer = whole;
    integer[1] += 4 << 20;
    let half = texture(FREE, (SIDE / 2, SIDE), IDENTITY, 0);
    for (words, named) in [
        (levels, "a texture with the words"),
        (integer, "a texture with the words"),
        (half, "as a texture with the words"),
        (
            texture(FREE, SIZE, IDENTITY, 27),
            "as a texture with the words",
        ),
        (
            texture(FREE + 0x100, SIZE, IDENTITY, 0),
            "are in the render target at 0x40000",
        ),
    ] {
        let drawn = format!("{named}: {words:08x?} was drawn");
        let error = title.submit(&textured(words)).expect_err(&drawn);
        assert!(error.detail.contains(named), "{named}: {error}");
    }
    // The index buffer inside the target.
    let mut inside = textured(whole);
    inside.insert(4, packet(0x26, &[FREE as u32 + 0x100, 0]));
    let error = title.submit(&inside).expect_err("indices");
    let named = "are in the render target at 0x40000";
    assert!(error.detail.contains(named), "{error}");
    assert!(title.host.last_frame().is_none(), "nothing was flipped");
}

/// One more vertex than there is memory for stops the draw, with its address.
#[test]
fn a_vertex_past_the_end_of_memory_stops_by_name() {
    let Some(title) = Title::new() else { return };
    prepare(&title);
    pattern(&title, 0);
    let mut frame = textured(texture(FREE, SIZE, IDENTITY, 0));
    frame.insert(4, config(0x24a, textured::OFFSET + 1));
    let error = title.submit(&frame).expect_err("past the end");
    assert!(error.detail.contains("guest memory"), "{error}");
    assert!(title.host.last_frame().is_none(), "nothing was flipped");
}
