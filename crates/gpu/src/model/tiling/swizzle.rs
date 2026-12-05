//! The PS5's (gfx10) swizzle modes. A surface is rows of blocks of 256 bytes, 4 KiB or 64 KiB;
//! inside a block, each bit of an element's byte offset is one bit of its x, its y, or in a
//! volume's thick block its z. The standard (S) and display (D) modes without an XOR are
//! built; any other is refused by name. A larger block's bits start with a smaller one's.
//!
//! reference-matched: rps5e `ps5gpu/src/tiling.rs:96-125` (the thin standard bits),
//! `tiling.rs:182-200` (thick blocks for volumes of `SW_4KB_S` and `SW_64KB_S`),
//! `tiling_equations.rs` (the display bits of `SW_64KB_D` and the thick bits of modes 5
//! and 9). rps5e checked its tables against the console's own address library.

use super::{Level, Order, Surface, SurfaceLayout};
use crate::model::Error;

/// The offset's bits from the lowest, by element size (1, 2, 4, 8 and 16 bytes): an axis and
/// which of its bits, or `..` for a bit that is always 0.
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

/// A mode's block, and where an element is inside it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Swizzle {
    /// Each bit's axis (0 x, 1 y, 2 z) and which of its bits; `None` is always 0.
    bits: [Option<(u8, u8)>; 16],
    count: u32,
    /// Elements per block side: x, y and z.
    pub block: [u32; 3],
}

impl Swizzle {
    /// `thick` is a volume's layout, which only the standard 4 KiB and 64 KiB modes have.
    pub fn new(mode: u32, element_bytes: u32, thick: bool) -> Result<Self, Error> {
        let refuse = || {
            let shape = if thick { "a volume" } else { "a surface" };
            let text = format!("{shape} of {element_bytes}-byte elements in swizzle mode {mode}");
            Err(Error::Unsupported(text))
        };
        let (count, display) = match mode {
            1 => (8, false),
            2 => (8, true),
            5 => (12, false),
            6 => (12, true),
            9 => (16, false),
            10 => (16, true),
            _ => return refuse(),
        };
        let size = element_bytes.trailing_zeros() as usize;
        if !element_bytes.is_power_of_two() || size >= STANDARD.len() || thick && count == 8 {
            return refuse();
        }
        let table = match (thick, display) {
            (true, true) => return refuse(),
            (true, false) => THICK,
            (false, true) => DISPLAY,
            (false, false) => STANDARD,
        };
        let mut found = Self {
            bits: [None; 16],
            count,
            block: [1; 3],
        };
        let pairs = table[size].as_bytes().as_chunks::<2>().0.iter();
        for (slot, [name, bit]) in found.bits.iter_mut().zip(pairs.take(count as usize)) {
            let axis = match name {
                b'x' => 0,
                b'y' => 1,
                b'z' => 2,
                _ => continue,
            };
            *slot = Some((axis, bit - b'0'));
            found.block[usize::from(axis)] *= 2;
        }
        Ok(found)
    }

    /// The bytes of one block.
    pub fn block_bytes(&self) -> u64 {
        1 << self.count
    }

    /// The byte offset inside its block of the element at `at` (x, y, z).
    pub fn inside(&self, at: [u32; 3]) -> u64 {
        let place = |(index, bit): (usize, &Option<(u8, u8)>)| match bit {
            Some((axis, which)) => u64::from(at[usize::from(*axis)] >> which & 1) << index,
            None => 0,
        };
        self.bits.iter().enumerate().map(place).sum()
    }
}

impl Surface {
    fn swizzle(&self, mode: u32) -> Result<Swizzle, Error> {
        Swizzle::new(mode, self.element_bytes, self.mode.order == Order::Thick)
    }

    /// The layout in swizzle mode `mode`. Only one level is built: gfx10's small levels share
    /// blocks (the mip tail), which isn't.
    pub(super) fn swizzled_layout(&self, mode: u32) -> Result<SurfaceLayout, Error> {
        if self.levels != 1 || self.padded {
            let text = format!("{self:?}: levels, or padding, in swizzle mode {mode}");
            return Err(Error::Unsupported(text));
        }
        let [width, height, depth] = self.swizzle(mode)?.block;
        let stored = |size: u32, block: u32| size.div_ceil(self.block).next_multiple_of(block);
        let (pitch, rows) = (stored(self.pitch, width), stored(self.height, height));
        let level = Level {
            columns: self.width.div_ceil(self.block),
            rows: self.height.div_ceil(self.block),
            slices: self.depth * self.layers,
            pitch,
            macro_tiled: false,
            offset: 0,
            slice_bytes: u64::from(pitch) * u64::from(rows) * u64::from(self.element_bytes),
        };
        let slices = self.depth.next_multiple_of(depth) * self.layers;
        Ok(SurfaceLayout {
            bytes: level.slice_bytes * u64::from(slices),
            levels: vec![level],
        })
    }

    /// The byte offset from the level's start of the element at `at` (x, y, and a slice: a
    /// volume's z or a layer).
    pub(super) fn swizzled_offset(swizzle: &Swizzle, level: &Level, at: [u32; 3]) -> u64 {
        let [x, y, slice] = at;
        let [width, height, depth] = swizzle.block;
        let across = u64::from(level.pitch / width);
        let index = u64::from(y / height) * across + u64::from(x / width);
        let group = u64::from(slice / depth) * level.slice_bytes * u64::from(depth);
        group + index * swizzle.block_bytes() + swizzle.inside(at)
    }

    /// As `read_level`, in swizzle mode `mode`.
    pub(super) fn read_swizzled(&self, bytes: &[u8], level: &Level, mode: u32) -> ReadResult {
        let swizzle = self.swizzle(mode)?;
        let size = self.element_bytes as usize;
        let elements = level.columns as usize * level.rows as usize * level.slices as usize;
        let mut out = Vec::with_capacity(elements * size);
        for slice in 0..level.slices {
            for y in 0..level.rows {
                for x in 0..level.columns {
                    let offset = Self::swizzled_offset(&swizzle, level, [x, y, slice]);
                    let place = (level.offset + offset) as usize;
                    let element = bytes.get(place..place + size).ok_or_else(|| {
                        Error::Request(format!("a surface's element is past its end: {place:#x}"))
                    })?;
                    out.extend_from_slice(element);
                }
            }
        }
        Ok(out)
    }
}

type ReadResult = Result<Vec<u8>, Error>;
