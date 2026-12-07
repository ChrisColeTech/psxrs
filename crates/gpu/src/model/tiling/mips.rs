//! The PS5's (gfx10) levels in a swizzle mode. Each array layer, or each slab of a thick
//! volume's slices (one block deep), holds the whole chain. The levels small enough share the
//! slab's first block (the mip tail), each at a fixed element place in it; the others follow
//! from the largest level number down, level 0 last, each in whole blocks.
//!
//! reference-matched: rps5e `ps5gpu/src/tiling_layout.rs:116-299` (thin and thick chains,
//! where the tail starts and its places), which rps5e checked against the console's address
//! library (`ADDRLIB_VECTORS`; `tests/gfx10_mips.rs` repeats some of them).

use super::{Arrangement, Level, Order, Surface, SurfaceLayout, Swizzle};
use crate::constants::tiling::{GFX10_LINEAR, TAIL_4K, TAIL_64K_FIRST, THICK_TAIL_UNIT};
use crate::model::Error;

const BLOCK_4K: u64 = 4096;
const BLOCK_64K: u64 = 65536;

/// A size at a level, rounded up: the elements a level's blocks are counted from.
fn up(size: u32, level: u32) -> u32 {
    size.div_ceil(1 << level).max(1)
}

/// The first level in the tail, or `levels` when none is.
fn first_tail(levels: u32, sides: [u32; 2], fits: [u32; 2], slots: u32) -> u32 {
    let fit = |level: u32| {
        up(sides[0], level) <= fits[0] && up(sides[1], level) <= fits[1] && levels - level <= slots
    };
    let first = (levels > 1).then(|| (0..levels).find(|&level| fit(level)));
    first.flatten().unwrap_or(levels)
}

/// The place of the `index`th level of a thin tail, for elements of `size` (log 2 bytes).
fn thin_place(block: u64, size: usize, index: usize) -> [u32; 2] {
    let (first, index) = match block {
        BLOCK_64K if index < 4 => (TAIL_64K_FIRST[size].as_slice(), index),
        BLOCK_64K => (TAIL_4K[size].as_slice(), index - 4),
        _ => (TAIL_4K[size].as_slice(), index),
    };
    [first[2 * index], first[2 * index + 1]]
}

/// Where a thick tail slot's level starts inside the block, in elements.
fn thick_place(slot: u32, unit: [u32; 2]) -> [u32; 2] {
    let offset = if slot > 6 { 16 << slot } else { slot << 8 };
    let bits = |first: u32| {
        (0..6)
            .map(|bit| (offset >> (first + 2 * bit) & 1) << bit)
            .sum()
    };
    let (x, y): (u32, u32) = (bits(9), bits(8));
    [x * unit[0], y * unit[1]]
}

/// How large a level may be to go in the tail, and how many levels it holds.
fn tail(block: u64, sides: [u32; 3], thick: bool) -> ([u32; 2], u32) {
    let [width, height, _] = sides;
    let log = block.trailing_zeros();
    match (thick, block) {
        (true, _) => {
            let fits = match log % 3 {
                0 => [width, height / 2],
                1 => [width / 2, height],
                _ => [width, height],
            };
            let effective = log - (log - 8) / 3;
            let slots = if effective <= 11 {
                1 + (1 << (effective - 9))
            } else {
                effective - 4
            };
            (fits, slots)
        }
        (false, BLOCK_4K) => ([width / 2, height], 8),
        (false, BLOCK_64K) => ([width / 2, height], 12),
        (false, _) => ([0, 0], 0),
    }
}

impl Surface {
    /// The first level in the mip tail, or `levels` when none is (and in a mode without
    /// swizzle blocks, which has no tail).
    pub fn tail_start(&self) -> Result<u32, Error> {
        let Arrangement::Swizzled { mode } = self.mode.arrangement else {
            return Ok(self.levels);
        };
        if mode == GFX10_LINEAR {
            return Ok(self.levels);
        }
        let thick = self.mode.order == Order::Thick;
        let swizzle = Swizzle::new(mode, self.element_bytes, thick)?;
        let sides = [self.width, self.height].map(|it| it.div_ceil(self.block));
        let (fits, slots) = tail(swizzle.block_bytes(), swizzle.block, thick);
        Ok(first_tail(self.levels, sides, fits, slots))
    }

    /// Every level's place in swizzle mode `swizzle`; `thick` for a volume's thick blocks.
    pub(super) fn chain(&self, swizzle: &Swizzle, thick: bool) -> SurfaceLayout {
        let [width, height, depth] = swizzle.block;
        let block = swizzle.block_bytes();
        let size = self.element_bytes.trailing_zeros() as usize;
        let sides = [self.width, self.height].map(|it| it.div_ceil(self.block));
        let (fits, slots) = tail(block, swizzle.block, thick);
        let first = first_tail(self.levels, sides, fits, slots);
        let mut offset = if first < self.levels { block } else { 0 };
        let mut levels = Vec::with_capacity(self.levels as usize);
        for level in (0..self.levels).rev() {
            let shown = |size: u32| (size >> level).max(1).div_ceil(self.block);
            let mut placed = Level {
                columns: shown(self.width),
                rows: shown(self.height),
                slices: (self.depth >> level).max(1) * self.layers,
                pitch: width,
                macro_tiled: false,
                offset: 0,
                slice_bytes: block / u64::from(depth),
                layer_bytes: 0,
                tail: [0; 2],
            };
            if level >= first {
                placed.tail = match thick {
                    true => thick_place(slots - 1 - (level - first), THICK_TAIL_UNIT[size]),
                    false => thin_place(block, size, (level - first) as usize),
                };
            } else {
                placed.pitch = up(sides[0], level).next_multiple_of(width);
                let rows = up(sides[1], level).next_multiple_of(height);
                let bytes = u64::from(placed.pitch / width) * u64::from(rows / height) * block;
                (placed.offset, placed.slice_bytes) = (offset, bytes / u64::from(depth));
                offset += bytes;
            }
            levels.push(placed);
        }
        levels.reverse();
        for level in &mut levels {
            level.layer_bytes = offset;
        }
        let slabs = self.depth.div_ceil(depth) * self.layers;
        SurfaceLayout {
            levels,
            bytes: offset * u64::from(slabs),
        }
    }
}
