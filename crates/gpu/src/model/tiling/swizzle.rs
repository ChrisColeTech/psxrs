//! The PS5's (gfx10) swizzle modes. A surface is rows of blocks of 256 bytes, 4 KiB or 64 KiB;
//! inside a block, each bit of an element's byte offset is an XOR of bits of its x, its y and
//! its slice (`equations.rs`): standard, display, render and depth, with and without an XOR,
//! thin; standard 4 KiB and 64 KiB thick for volumes. Any other is refused by name. A mode
//! with an XOR also takes the surface address's offset in its block (the pipe and bank XOR),
//! which every element's offset in its block is XORed with.
//!
//! reference-matched: rps5e `ps5gpu/src/tiling.rs:154-163` (the pipe and bank XOR of a T#
//! address), `tiling.rs:182-230` (thick and thin block sides); AnyPS5
//! `ColorTargetLayout.cpp:193` (`block * blockBytes + (inBlock ^ pipeBankXor)`).

use super::equations::{Bit, equation};
use super::{Level, Order, Surface, SurfaceLayout};
use crate::constants::tiling::GFX10_LINEAR;
use crate::model::Error;

/// The modes whose surface address carries a pipe and bank XOR, and its bits there.
const XOR_4K: [u32; 2] = [21, 22];
const XOR_64K: [u32; 4] = [24, 25, 26, 27];

/// A mode's block, and where an element is inside it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Swizzle {
    bits: [Bit; 16],
    count: u32,
    /// Elements per block side: x, y and z.
    pub block: [u32; 3],
}

impl Swizzle {
    /// `thick` is a volume's layout, which only the standard 4 KiB and 64 KiB modes have.
    pub fn new(mode: u32, element_bytes: u32, thick: bool) -> Result<Self, Error> {
        let size = element_bytes.trailing_zeros() as usize;
        let found = equation(mode, size, thick).filter(|_| element_bytes.is_power_of_two());
        let Some((bits, count)) = found else {
            let shape = if thick { "a volume" } else { "a surface" };
            let text = format!("{shape} of {element_bytes}-byte elements in swizzle mode {mode}");
            return Err(Error::Unsupported(text));
        };
        let block = match thick {
            // Each axis bit is one offset bit.
            true => [0, 1, 2].map(|axis| 1 << bits.iter().filter(|it| it[axis] != 0).count()),
            false => {
                let total = count - size as u32;
                [1 << total.div_ceil(2), 1 << (total / 2), 1]
            }
        };
        Ok(Self { bits, count, block })
    }

    /// The bytes of one block.
    pub fn block_bytes(&self) -> u64 {
        1 << self.count
    }

    /// The byte offset inside its block of the element at `at` (x, y, slice).
    pub fn inside(&self, at: [u32; 3]) -> u64 {
        let parity = |bit: &Bit| {
            (0..3)
                .map(|axis| (at[axis] & bit[axis]).count_ones())
                .sum::<u32>()
        };
        let place = |(index, bit): (usize, &Bit)| u64::from(parity(bit) & 1) << index;
        self.bits.iter().enumerate().map(place).sum()
    }

    /// The pipe and bank XOR an address of a surface in `mode` carries: its offset inside the
    /// block, in a mode with an XOR; 0 in any other.
    pub fn address_xor(mode: u32, address: u64) -> u64 {
        match mode {
            mode if XOR_4K.contains(&mode) => address & 0xfff,
            mode if XOR_64K.contains(&mode) => address & 0xffff,
            _ => 0,
        }
    }
}

impl Surface {
    fn swizzle(&self, mode: u32) -> Result<Swizzle, Error> {
        Swizzle::new(mode, self.element_bytes, self.mode.order == Order::Thick)
    }

    /// The layout in swizzle mode `mode`, every level (`mips.rs`). A pitch past the width
    /// (a linear surface's) and padding have no place here.
    pub(super) fn swizzled_layout(&self, mode: u32) -> Result<SurfaceLayout, Error> {
        if self.padded || self.pitch != self.width {
            let text = format!("{self:?}: a pitch, or padding, in swizzle mode {mode}");
            return Err(Error::Unsupported(text));
        }
        if mode == GFX10_LINEAR {
            return Ok(self.rows_layout());
        }
        Ok(self.chain(&self.swizzle(mode)?, self.mode.order == Order::Thick))
    }

    /// The byte offset from the level's start of the element at `at` (x, y, and a slice: a
    /// volume's z or a layer); `xor` is the surface address's pipe and bank XOR.
    pub(super) fn swizzled_offset(swizzle: &Swizzle, level: &Level, at: [u32; 3], xor: u32) -> u64 {
        let [x, y, slice] = at;
        let (x, y) = (x + level.tail[0], y + level.tail[1]);
        let [width, height, depth] = swizzle.block;
        let across = u64::from(level.pitch / width);
        let index = u64::from(y / height) * across + u64::from(x / width);
        let group = u64::from(slice / depth) * level.layer_bytes;
        let inside = swizzle.inside([x, y, slice]) ^ u64::from(xor);
        group + index * swizzle.block_bytes() + inside
    }

    /// As `read_level`, in swizzle mode `mode`, with the address's pipe and bank XOR `xor`.
    /// Each bit of an element's place in its block is a parity of its x, y and slice bits, so
    /// the place is the XOR of the places of (x, 0, 0), (0, y, 0) and (0, 0, slice): each
    /// column's block and place are worked out once, then each row's, not per element.
    pub(super) fn read_swizzled(
        &self,
        bytes: &[u8],
        level: &Level,
        (mode, xor): (u32, u32),
    ) -> ReadResult {
        let swizzle = self.swizzle(mode)?;
        let size = self.element_bytes as usize;
        let elements = level.columns as usize * level.rows as usize * level.slices as usize;
        let mut out = Vec::with_capacity(elements * size);
        let [width, height, depth] = swizzle.block;
        let (block, across) = (swizzle.block_bytes(), u64::from(level.pitch / width));
        let columns: Vec<(u64, u64)> = (0..level.columns)
            .map(|x| x + level.tail[0])
            .map(|x| (u64::from(x / width) * block, swizzle.inside([x, 0, 0])))
            .collect();
        for slice in 0..level.slices {
            let group = u64::from(slice / depth) * level.layer_bytes;
            let layer = swizzle.inside([0, 0, slice]) ^ u64::from(xor);
            for y in (0..level.rows).map(|y| y + level.tail[1]) {
                let row = level.offset + group + u64::from(y / height) * across * block;
                let inside = layer ^ swizzle.inside([0, y, 0]);
                for &(column, across_x) in &columns {
                    let place = (row + column + (across_x ^ inside)) as usize;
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
