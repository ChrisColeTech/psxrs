//! A synthetic draw like the title's: two triangles that test depths from -1 to 1. It is used
//! with `gfx10_words`, `gfx10_title`, `gfx10_textured` and `gfx10_htile`.
#![allow(dead_code, clippy::panic)]

use crate::htile::{self, DEPTH, HTILE, STENCIL};
use crate::textured::{self, CORNERS, indexed, state_with};
use crate::title::{SIDE, Title, display, flip, solid};
use crate::words::{context, depth, rectangles};

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

/// The title, with the triangles' programs in memory. `None` unless the GPU runs are on.
pub fn prepared() -> Option<Title> {
    let title = htile::prepared()?;
    textured::prepare(&title);
    Some(title)
}

/// Less or equal, no depth write, and clip space from -w to w: the title's registers. The
/// triangles are green, and a flip follows.
pub fn test() -> Vec<Vec<u32>> {
    vec![
        rectangles(SIDE, SIDE),
        [context(0x204, &[0]), context(0, &[0])].concat(),
        context(0x200, &[0x0070_07b2]),
        depth(DEPTH, STENCIL, (SIDE, SIDE), HTILE),
        display(),
        state_with(solid(GREEN)),
        indexed(),
        flip(),
    ]
}

/// A full clear of depth to this value, over red.
pub fn clear(value: f32) -> Vec<Vec<u32>> {
    let mut packets = htile::clear(&[]);
    // The last test's offset and index type don't change a draw without indices.
    packets[6] = crate::words::clears(value, 0);
    packets.insert(0, crate::words::config(0x24a, 0));
    packets
}

/// The triangles' corners over the whole target: z/w is `left` and `right` at its sides, with
/// these w.
pub fn slope([left, right]: [f32; 2], [left_w, right_w]: [f32; 2]) -> [[f32; 4]; 4] {
    CORNERS.map(|[x, y]| {
        let (z, w) = if x == 0.0 {
            (left, left_w)
        } else {
            (right, right_w)
        };
        [(2.0 * x - 1.0) * w, (1.0 - 2.0 * y) * w, z * w, w]
    })
}

/// Draws the triangles after a clear to `stored`, and answers which pixels they drew.
pub fn drawn(title: &Title, stored: f32, corners: [[f32; 4]; 4]) -> Vec<bool> {
    textured::positions(title, corners);
    let packets = [clear(stored), test()].concat();
    assert_eq!(title.submit(&packets), Ok(0));
    let pixel = |texel: &[u8; 4]| match texel {
        [0, 255, 0, 255] => true,
        [255, 0, 0, 255] => false,
        other => panic!("neither red nor green: {other:?}"),
    };
    title.frame().iter().map(pixel).collect()
}
