//! Synthetic clears and tests of a depth surface with HTILE. It is used with `gfx10_words` and
//! `gfx10_title`.
#![allow(dead_code)]

use crate::title::{FREE, SIDE, Title, display, flip, rectangle, solid};
use crate::words::{clears, context, depth, draw, no_color, rectangles};

pub const DEPTH: u64 = FREE + 0x2_0000;
pub const STENCIL: u64 = FREE + 0x3_0000;
pub const HTILE: u64 = FREE + 0x4_0000;
/// Depth, stencil and HTILE, which follow each other, and 4 KiB on each side.
pub const AROUND: (u64, usize) = (DEPTH - 0x1000, 0x2_8000 + 0x2000);
pub const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

/// The title, with other values than zero in and around the surface's memory.
pub fn prepared() -> Option<Title> {
    let title = Title::new()?;
    let bytes: Vec<u8> = (0..AROUND.1).map(|at| (at / 5) as u8 | 1).collect();
    title.put(AROUND.0, &bytes);
    Some(title)
}

/// A rectangle at this depth, in this colour.
pub fn shade(z: f32, color: [f32; 4]) -> Vec<u32> {
    [rectangle(-1.0, z), solid(color), draw(3)].concat()
}

/// Fills the display buffer with red, with no depth. Then a clear of depth to 0.5.
pub fn clear(more: &[u32]) -> Vec<Vec<u32>> {
    vec![
        rectangles(SIDE, SIDE),
        context(0, &[0]),
        context(0x200, &[0x0070_07b0]),
        display(),
        shade(0.0, RED),
        depth(DEPTH, STENCIL, (SIDE, SIDE), HTILE),
        clears(0.5, 0),
        context(0x200, &[0x777]),
        [no_color(), rectangle(-1.0, 1.0), more.to_vec(), draw(3)].concat(),
    ]
}

/// A green rectangle over everything, where its depth is less than the surface's, and a flip.
pub fn test(z: f32) -> Vec<Vec<u32>> {
    vec![
        rectangles(SIDE, SIDE),
        context(0x94, &[0x8000_0000, SIDE << 16 | SIDE]),
        depth(DEPTH, STENCIL, (SIDE, SIDE), HTILE),
        display(),
        [context(0, &[0]), context(0x200, &[0x12])].concat(),
        shade(z, GREEN),
        flip(),
    ]
}

/// Submits packets that must be refused with all of these in the reason.
pub fn refused(title: &Title, packets: &[Vec<u32>], parts: &[&str]) {
    let error = title.submit(packets).expect_err("refused");
    for part in parts {
        assert!(error.detail.contains(part), "{part}: {error}");
    }
}
