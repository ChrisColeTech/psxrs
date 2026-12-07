//! Where an element is inside a level.
//! reference-matched: shadPS4Plus `host_shaders/tiling.comp:110-211` (the element order inside
//! a micro tile), `:214-239` (1D) and `:334-409` (2D: the byte position without pipe and bank,
//! whose low 8 bits stay low while the rest moves above the pipe and bank bits).

use super::macro_tile::MacroTile;
use super::{Arrangement, Level, Order, Surface};
use crate::constants::tiling::*;
use crate::model::Error;

/// The bits of an element's place in its micro tile, low to high: an axis (0 x, 1 y, 2 slice)
/// and which of that coordinate's bits.
const THIN: [(usize, u32); 6] = [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)];
const DISPLAY: [[(usize, u32); 6]; 5] = [
    [(0, 0), (0, 1), (0, 2), (1, 1), (1, 0), (1, 2)],
    [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2)],
    [(0, 0), (0, 1), (1, 0), (0, 2), (1, 1), (1, 2)],
    [(0, 0), (1, 0), (0, 1), (0, 2), (1, 1), (1, 2)],
    [(1, 0), (0, 0), (0, 1), (0, 2), (1, 1), (1, 2)],
];
/// Up to 16 bits, 32 bits, and 64 bits or more.
const THICK: [[(usize, u32); 8]; 3] = {
    let (x2, y2) = ((0, 2), (1, 2));
    [
        [(0, 0), (1, 0), (0, 1), (1, 1), (2, 0), (2, 1), x2, y2],
        [(0, 0), (1, 0), (0, 1), (2, 0), (1, 1), (2, 1), x2, y2],
        [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1), x2, y2],
    ]
};

/// An element's place in its micro tile, counted in elements.
fn index_in_tile(order: Order, element_bytes: u32, at: [u32; 3]) -> u32 {
    let size = element_bytes.ilog2() as usize;
    let bits: &[(usize, u32)] = match order {
        Order::Thin => &THIN,
        Order::Display => &DISPLAY[size.min(4)],
        Order::Thick => &THICK[size.saturating_sub(1).min(2)],
    };
    let place = |(index, (axis, bit)): (usize, &(usize, u32))| (at[*axis] >> bit & 1) << index;
    bits.iter().enumerate().map(place).sum()
}

impl Surface {
    /// The byte offset from the level's start of the element at `at` (x, y, slice).
    /// `swizzle` is the pipe and bank swizzle the surface's address carries.
    pub fn element_offset(&self, level: &Level, at: [u32; 3], swizzle: u32) -> u64 {
        let [x, y, slice] = at;
        let bytes = u64::from(self.element_bytes);
        let split = match (self.mode.arrangement, level.macro_tiled) {
            (Arrangement::Linear { .. }, _) => {
                let row = u64::from(y) * u64::from(level.pitch) + u64::from(x);
                return u64::from(slice) * level.slice_bytes + row * bytes;
            }
            (Arrangement::Macro { split }, true) => split,
            (Arrangement::Swizzled { mode: GFX10_LINEAR }, _) => {
                return self.rows_offset(level, at);
            }
            // `layout` has refused a mode without a rule, so there is one.
            (Arrangement::Swizzled { mode }, _) => {
                let thick = self.mode.order == Order::Thick;
                return match super::Swizzle::new(mode, self.element_bytes, thick) {
                    Ok(found) => Self::swizzled_offset(&found, level, at, swizzle),
                    Err(_) => u64::MAX,
                };
            }
            _ => return self.micro_offset(level, at),
        };
        let tile = MacroTile::new(self.element_bytes, split);
        let inside = index_in_tile(self.mode.order, self.element_bytes, at) * self.element_bytes;
        let (part, inside) = (inside / tile.split_bytes, inside % tile.split_bytes);
        let across = u64::from(level.pitch / tile.width);
        let index = u64::from(y / tile.height) * across + u64::from(x / tile.width);
        let (tile_x, tile_y) = (x / MICRO_TILE, y / MICRO_TILE);
        let part_bytes = level.slice_bytes / u64::from(tile.splits);
        let parts = u64::from(tile.splits) * u64::from(slice) + u64::from(part);
        // A part's share of one pipe and bank is the part over all of them.
        let before = parts * part_bytes / u64::from(PIPES * tile.banks);
        let row = u64::from(tile_y % tile.bank_height) * u64::from(tile.split_bytes);
        let total = before + index * tile.share() + row + u64::from(inside);
        let pipe = u64::from(tile.pipe(tile_x, tile_y, swizzle));
        let bank = u64::from(tile.bank((tile_x, tile_y), slice, part, swizzle));
        let low = total & ((1 << PIPE_INTERLEAVE_BITS) - 1);
        let above = PIPE_INTERLEAVE_BITS + PIPE_BITS;
        low | pipe << PIPE_INTERLEAVE_BITS
            | bank << above
            | total >> PIPE_INTERLEAVE_BITS << (above + tile.banks.ilog2())
    }

    fn micro_offset(&self, level: &Level, at: [u32; 3]) -> u64 {
        let [x, y, slice] = at;
        let thickness = self.mode.thickness();
        let bytes = u64::from(self.element_bytes);
        let tile_bytes = u64::from(MICRO_TILE * MICRO_TILE * thickness) * bytes;
        let across = u64::from(level.pitch / MICRO_TILE);
        let tile = u64::from(y / MICRO_TILE) * across + u64::from(x / MICRO_TILE);
        let group = u64::from(slice / thickness) * level.slice_bytes * u64::from(thickness);
        let inside = index_in_tile(self.mode.order, self.element_bytes, at);
        group + tile * tile_bytes + u64::from(inside) * bytes
    }

    /// A level's shown elements, slice after slice as tight rows, out of the surface's bytes.
    pub fn read_level(&self, bytes: &[u8], level: &Level, swizzle: u32) -> Result<Vec<u8>, Error> {
        match self.mode.arrangement {
            Arrangement::Swizzled { mode: GFX10_LINEAR } => return self.read_rows(bytes, level),
            Arrangement::Swizzled { mode } => {
                return self.read_swizzled(bytes, level, (mode, swizzle));
            }
            Arrangement::Linear { .. } => return self.read_linear(bytes, level),
            Arrangement::Macro { .. } | Arrangement::Micro => {}
        }
        let size = self.element_bytes as usize;
        let elements = level.columns as usize * level.rows as usize * level.slices as usize;
        let mut out = Vec::with_capacity(elements * size);
        for slice in 0..level.slices {
            for y in 0..level.rows {
                for x in 0..level.columns {
                    let place = level.offset + self.element_offset(level, [x, y, slice], swizzle);
                    let place = place as usize;
                    let element = bytes.get(place..place + size).ok_or_else(|| {
                        Error::Request(format!("a surface's element is past its end: {place:#x}"))
                    })?;
                    out.extend_from_slice(element);
                }
            }
        }
        Ok(out)
    }

    /// As `read_level`, for a linear surface: each row's elements are side by side in memory
    /// (`element_offset`), so a row is one copy. A video's planes are read anew every frame.
    fn read_linear(&self, bytes: &[u8], level: &Level) -> Result<Vec<u8>, Error> {
        let size = u64::from(self.element_bytes);
        let row = level.columns as usize * size as usize;
        let mut out = Vec::with_capacity(row * level.rows as usize * level.slices as usize);
        for slice in 0..level.slices {
            for y in 0..level.rows {
                let line = u64::from(y) * u64::from(level.pitch) * size;
                let place = level.offset + u64::from(slice) * level.slice_bytes + line;
                let place = usize::try_from(place).unwrap_or(usize::MAX);
                let found = place.checked_add(row).and_then(|end| bytes.get(place..end));
                let found = found.ok_or_else(|| {
                    Error::Request(format!("a surface's row is past its end: {place:#x}"))
                })?;
                out.extend_from_slice(found);
            }
        }
        Ok(out)
    }
}
