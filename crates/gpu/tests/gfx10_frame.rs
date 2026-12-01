#![allow(clippy::expect_used)]

//! PS5 frames from synthetic command buffers and programs, on physical device 1. Opt-in:
//! `PSXRS_VULKAN=1`. Each goes through the real submit, queue, renderer, VideoOut flip and
//! presenter, and the frame shown is read back and compared byte by byte.

#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use title::{ATTRIBUTE, DISPLAY, FREE, LABEL, SIDE, Title, display, flip, rectangle, solid};
use words::{clears, color, context, depth, draw, no_color, packet, pixel, rectangles};

const STENCIL: u64 = FREE + 0x1_0000;

/// A rectangle's fourth corner is made from the other three, for the position and the
/// attribute. This program would put vertex 3 in the wrong place with the wrong attribute, so
/// drawing its vertices 0 to 3 as a strip would fail here. The display buffer is blue first
/// (order 1), and red and green have to come out in their own places.
#[test]
fn a_rectangles_fourth_corner_is_made_for_position_and_attribute() {
    let Some(title) = Title::new() else { return };
    let frame = [
        rectangles(SIDE, SIDE),
        rectangle(-1.0, 0.0),
        pixel(ATTRIBUTE, 3, 9, &[]),
        context(0x191, &[0]),
        display(),
        draw(3),
        flip(),
    ];
    assert_eq!(title.submit(&frame), Ok(0));
    assert_eq!(title.get(LABEL, 4), 2u32.to_le_bytes(), "after the draw");
    let texels = title.frame();
    for (index, texel) in (0..).zip(&texels) {
        let (x, y) = (index % SIDE, index / SIDE);
        // Attribute x is 0 at the left edge and 1 at the right, y is 0 at the bottom.
        let unit = |at: u32| (((2 * at + 1) as f32 / (2 * SIDE) as f32) * 255.0).round() as u8;
        let wanted = [unit(x), unit(SIDE - 1 - y), 0, 255];
        assert_eq!(*texel, wanted, "({x}, {y})");
    }
}

/// Three vertices with no corner aren't a rectangle, and the references differ on them. The
/// draw stops by name, and so do the flip and the release after it.
#[test]
fn three_vertices_that_are_no_rectangle_stop_by_name() {
    let Some(title) = Title::new() else { return };
    let frame = [
        rectangles(SIDE, SIDE),
        rectangle(-0.5, 0.0),
        solid([1.0; 4]),
        display(),
        draw(3),
        flip(),
    ];
    let error = title.submit(&frame).expect_err("no corner");
    for part in ["aren't all rectangles", "1 rectangles made 0 triangles"] {
        assert!(error.detail.contains(part), "{part}: {error}");
    }
    assert!(title.host.last_frame().is_none(), "nothing was flipped");
    assert_eq!(title.get(LABEL, 4), [0; 4], "nothing after the draw ran");
}

/// What was rendered is what a flip shows. The buffer's memory holds one value, which would be
/// shown if nothing had been rendered, and then the CPU writes over all of it, with one value
/// and with others. As on the PS4, none of it is shown.
#[test]
fn a_flip_shows_what_was_rendered_and_never_its_old_memory() {
    let Some(title) = Title::new() else { return };
    let show = [flip()];
    title.put(DISPLAY, &[0x77; 0x1_0000]);
    assert_eq!(title.submit(&show), Ok(0));
    let old = [0x77; 4];
    assert!(
        title.frame().iter().all(|texel| *texel == old),
        "from memory"
    );
    let clear = [
        rectangles(SIDE, SIDE),
        rectangle(-1.0, 0.0),
        solid([0.2, 0.4, 0.6, 0.8]),
        display(),
        draw(3),
        flip(),
    ];
    assert_eq!(title.submit(&clear), Ok(0));
    // The stored values, with no sRGB conversion.
    let rendered = |title: &Title| title.frame().iter().all(|it| *it == [51, 102, 153, 204]);
    assert!(rendered(&title), "{:?}", title.frame()[0]);
    for written in [[0x99, 0x99], [0x12, 0x34]] {
        title.put(DISPLAY, &written.repeat(0x8000));
        assert_eq!(title.submit(&show), Ok(0));
        assert!(rendered(&title), "{written:x?}: {:?}", title.frame()[0]);
    }
    assert_eq!(title.get(DISPLAY, 2), [0x12, 0x34], "memory isn't written");
}

/// A clear writes the depth everywhere, whatever the rectangle's own depth is. Later draws are
/// kept or rejected by it, and the pixels say which.
#[test]
fn a_depth_clear_rejects_and_accepts_later_draws() {
    let Some(title) = Title::new() else { return };
    let surface = || depth(FREE, STENCIL, (SIDE, SIDE), 0);
    let less = || [context(0, &[0]), context(0x200, &[0x16])].concat();
    let shade = |z: f32, shade: [f32; 4]| [rectangle(-1.0, z), solid(shade), draw(3)].concat();
    for (cleared, z, passes) in [(0.5, 0.75, false), (0.5, 0.25, true), (0.25, 0.375, false)] {
        let frame = [
            rectangles(SIDE, SIDE),
            display(),
            shade(0.0, [1.0, 0.0, 0.0, 1.0]),
            // This rectangle's own depth is 1. Its test would fail, and it has no colour.
            surface(),
            clears(cleared, 0),
            context(0x200, &[0x716]),
            [no_color(), rectangle(-1.0, 1.0), draw(3)].concat(),
            display(),
            less(),
            shade(z, [0.0, 1.0, 0.0, 1.0]),
            flip(),
        ];
        assert_eq!(title.submit(&frame), Ok(0));
        let wanted = if passes {
            [0, 255, 0, 255]
        } else {
            [255, 0, 0, 255]
        };
        let texels = title.frame();
        let same = texels.iter().all(|texel| *texel == wanted);
        assert!(same, "{z} after a clear to {cleared}: {:?}", texels[0]);
    }
}

/// Each use of a target that nothing here can keep right stops the buffer by name, before
/// anything after it runs.
#[test]
fn an_unsupported_use_of_a_target_stops_by_name() {
    let Some(title) = Title::new() else { return };
    let base = || {
        [
            rectangles(SIDE, SIDE),
            rectangle(-1.0, 0.0),
            solid([1.0; 4]),
        ]
        .concat()
    };
    let first = [base(), color(FREE, (SIDE, SIDE), 0, 0), draw(3)];
    assert_eq!(title.submit(&first), Ok(0));
    let small = SIDE / 2;
    let write = packet(0x37, &[0x500, FREE as u32 + 0x100, 0, 1]);
    let wait = packet(0x3c, &[0x13, FREE as u32, 0, 0, 0, 0]);
    let blended = [
        color(FREE + 0x8_0000, (SIDE, SIDE), 0, 0),
        context(0x1e0, &[1 << 30 | 1]),
    ];
    for (use_, named) in [
        (color(FREE, (SIDE, SIDE), 0, 1), "it was drawn into as"),
        (color(FREE, (small, SIDE), 0, 0), "it was drawn into as"),
        (color(FREE + 0x100, (SIDE, SIDE), 0, 0), "overlaps"),
        (blended.concat(), "and nothing was drawn there"),
        (write, "are in the render target at 0x40000"),
        (wait, "are in the render target at 0x40000"),
    ] {
        let error = title.submit(&[base(), use_, draw(3), flip()]);
        let error = error.expect_err(named);
        assert!(error.detail.contains(named), "{named}: {error}");
        assert!(title.host.last_frame().is_none(), "{named}");
    }
    assert_eq!(title.get(FREE, 0x200), vec![0; 0x200], "never written");
}
