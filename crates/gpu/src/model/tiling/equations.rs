//! The PS5's (gfx10) swizzle equations: for each bit of an element's byte offset inside its
//! block, the bits of x, y and the slice (a layer, or a volume's z in a thick block) XORed into
//! it. Tables are by element size (1, 2, 4, 8 and 16 bytes), from the lowest bit, two
//! characters a bit: an axis and which of its bits, or `..` for a bit that is always 0 (or,
//! in the render and depth tables, one `OVERLAY_RZ` gives).
//!
//! - standard (S) and display (D), thin and thick: 256 bytes, 4 KiB, 64 KiB (modes 1, 2, 5, 6,
//!   9, 10);
//! - their `_T` and `_X` forms (17, 18; 21, 22, 25, 26): the same bits, with bits 8 to 11 each
//!   XORed with one more x or y bit, the top two of each axis in the 64 KiB standard block
//!   (`TOPS`), and in an `_X` mode with slice bits 3, 2, 1 and 0;
//! - render (R, 27) and depth (Z, 24) `_X`, 64 KiB: their own bits, bits 8 to 11 the same for
//!   every size.
//!
//! reference-matched: rps5e `ps5gpu/src/tiling.rs:96-125`, `tiling_equations.rs` (every mode
//! and size, generated from the address library's GFX10 tables), checked by rps5e against the
//! console's own tiler (`SYSTEM_TILER_VECTORS`, some of which `tests/gfx10_swizzle_modes.rs`
//! repeats).

const STANDARD: [&str; 5] = [
    "x0x1x2x3y0y1y2y3y4x4y5x5y6x6y7x7",
    "..x0x1x2y0y1y2x3y3x4y4x5y5x6y6x7",
    "....x0x1y0y1y2x2y3x3y4x4y5x5y6x6",
    "......x0y0y1x1x2y2x3y3x4y4x5y5x6",
    "........y0y1x0x1y2x2y3x3y4x4y5x5",
];
const DISPLAY: [&str; 5] = [
    "x0x1x2y1y0y2x3y3y4x4y5x5y6x6y7x7",
    "..x0x1x2y0y1y2x3y3x4y4x5y5x6y6x7",
    "....x0x1y0y1y2x2y3x3y4x4y5x5y6x6",
    "......x0y0x1x2y1y2x3y3x4y4x5y5x6",
    "........x0y0x1y1y2x2y3x3y4x4y5x5",
];
const THICK: [&str; 5] = [
    "x0x1z0y0z1y1x2z2y2x3z3y3x4z4y4x5",
    "..x0z0y0z1y1x1z2y2x2z3y3x3z4y4x4",
    "....x0y0z0y1x1z1y2x2z2y3x3z3y4x4",
    "......x0z0y0x1z1y1x2z2y2x3z3y3x4",
    "........z0y0x0z1y1x1z2y2x2z3y3x3",
];
const RENDER: [&str; 5] = [
    "x0x1x2y1y0y2x3y4........y6x6y7x7",
    "..x0x1x2y0y1y2x3........y4x6y6x7",
    "....x0x1y0y1y2x2........y3x4y6x6",
    "......x0y0x1x2y1........y2x3y4x6",
    "........x0y0x1y1........y2x2y3x4",
];
const DEPTH: [&str; 5] = [
    "x0y0x1y1x2y2x3y4........y6x6y7x7",
    "..x0y0x1y1x2y2x3........y4x6y6x7",
    "....x0y0x1y1x2y2........y3x4y6x6",
    "......x0y0x1y1x2........y2x3y4x6",
    "........x0y0x1y1........y2x2y3x4",
];
/// Bits 8 to 11 of the render and depth modes, as x, y and slice masks.
const OVERLAY_RZ: [[u32; 3]; 4] = [[8, 8, 8], [16, 16, 4], [64, 32, 2], [32, 64, 1]];
/// The top x and y bits of the 64 KiB standard block, by element size.
const TOPS: [(u32, u32); 5] = [(7, 7), (7, 6), (6, 6), (6, 5), (5, 5)];

/// One offset bit: the x, y and slice bits XORed into it.
pub(super) type Bit = [u32; 3];

/// A mode's offset bits, and how many there are (the block's size); `None` without a rule.
pub(super) fn equation(mode: u32, size: usize, thick: bool) -> Option<([Bit; 16], u32)> {
    let (table, count, tops, slices) = match (mode, thick) {
        (5 | 9, true) => (THICK, if mode == 5 { 12 } else { 16 }, false, false),
        (_, true) => return None,
        (1, _) => (STANDARD, 8, false, false),
        (2, _) => (DISPLAY, 8, false, false),
        (5, _) => (STANDARD, 12, false, false),
        (6, _) => (DISPLAY, 12, false, false),
        (9, _) => (STANDARD, 16, false, false),
        (10, _) => (DISPLAY, 16, false, false),
        (17, _) => (STANDARD, 16, true, false),
        (18, _) => (DISPLAY, 16, true, false),
        (21, _) => (STANDARD, 12, true, true),
        (22, _) => (DISPLAY, 12, true, true),
        (25, _) => (STANDARD, 16, true, true),
        (26, _) => (DISPLAY, 16, true, true),
        (24, _) => (DEPTH, 16, false, false),
        (27, _) => (RENDER, 16, false, false),
        _ => return None,
    };
    let mut bits = [[0; 3]; 16];
    let pairs = table.get(size)?.as_bytes().as_chunks::<2>().0.iter();
    for (slot, [name, bit]) in bits.iter_mut().zip(pairs).take(count as usize) {
        let axis = match name {
            b'x' => 0,
            b'y' => 1,
            b'z' => 2,
            _ => continue,
        };
        slot[axis] = 1 << (bit - b'0');
    }
    if matches!(mode, 24 | 27) {
        bits[8..12].copy_from_slice(&OVERLAY_RZ);
    }
    if tops {
        let (x, y) = TOPS[size];
        let extra = [
            [1 << x, 0],
            [0, 1 << y],
            [1 << (x - 1), 0],
            [0, 1 << (y - 1)],
        ];
        for (index, (slot, [x, y])) in bits[8..12].iter_mut().zip(extra).enumerate() {
            slot[0] ^= x;
            slot[1] ^= y;
            if slices {
                slot[2] ^= 8 >> index;
            }
        }
    }
    Some((bits, count))
}
