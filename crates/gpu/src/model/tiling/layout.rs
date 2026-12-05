//! Where a surface's levels and slices lie, and reading them out as rows. Levels follow each
//! other; each holds all its slices.
//! reference-matched: shadPS4Plus `video_core/texture_cache/tile.h:301-349`,
//! `image_info.cpp:153-211` (a level of a 2D mode smaller than one macro tile is 1D). The 1D
//! thin and thick sizes also equal the data size in the header of all 139,642 textures in the
//! titles' GNF headers (`docs/waves/evidence/tile-census-20261201.txt`).

use super::macro_tile::MacroTile;
use super::{Arrangement, TileMode};
use crate::constants::tiling::*;
use crate::model::Error;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Surface {
    pub mode: TileMode,
    pub element_bytes: u32,
    /// Texels per element side: 4 for block-compressed formats, else 1.
    pub block: u32,
    pub width: u32,
    pub height: u32,
    /// Texels per row of level 0 in memory.
    pub pitch: u32,
    /// Slices of a volume; 1 otherwise.
    pub depth: u32,
    /// Array layers or cube faces; 1 otherwise.
    pub layers: u32,
    pub levels: u32,
    /// Sizes in memory, and the layer count, are rounded up to powers of two.
    pub padded: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Level {
    /// Elements shown per row, rows of them, and slices (volume slices or layers).
    pub columns: u32,
    pub rows: u32,
    pub slices: u32,
    /// Elements per row in memory.
    pub pitch: u32,
    pub macro_tiled: bool,
    pub offset: u64,
    pub slice_bytes: u64,
    /// The PS5's: bytes from one slice (a thick block's slices) of the level to the next,
    /// since each slice holds every level; and where the level's elements start inside the
    /// block the smallest levels share (the mip tail), or 0.
    pub layer_bytes: u64,
    pub tail: [u32; 2],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurfaceLayout {
    pub levels: Vec<Level>,
    /// The bytes all levels cover in memory.
    pub bytes: u64,
}

impl Surface {
    pub fn layout(&self) -> Result<SurfaceLayout, Error> {
        let sizes = [self.width, self.height, self.depth, self.layers];
        let largest = self.width.max(self.height).max(self.depth);
        if sizes.contains(&0) || self.pitch < self.width || self.levels.wrapping_sub(1) > 15 {
            return Err(Error::Request(format!("{self:?} is not a surface")));
        }
        if self.levels > largest.ilog2() + 1 {
            return Err(Error::Request(format!("{self:?} has too many levels")));
        }
        if !self.element_bytes.is_power_of_two() || self.element_bytes > 16 {
            let bytes = self.element_bytes;
            return Err(Error::Unsupported(format!("elements of {bytes} bytes")));
        }
        if let Arrangement::Swizzled { mode } = self.mode.arrangement {
            return self.swizzled_layout(mode);
        }
        let mut layout = SurfaceLayout {
            levels: Vec::new(),
            bytes: 0,
        };
        for level in 0..self.levels {
            let (placed, slices) = self.level(level, layout.bytes);
            layout.bytes += placed.slice_bytes * u64::from(slices);
            layout.levels.push(placed);
        }
        Ok(layout)
    }

    /// A level at `offset`, and how many slices it has in memory.
    fn level(&self, level: u32, offset: u64) -> (Level, u32) {
        let pad = |size: u32| match self.padded {
            true => size.next_power_of_two(),
            false => size,
        };
        let shown = |size: u32| (size >> level).max(1);
        let stored = |size: u32| pad(shown(size)).div_ceil(self.block);
        let (mut pitch, mut rows) = (stored(self.pitch), stored(self.height));
        let thickness = self.mode.thickness();
        let depth = pad(shown(self.depth)).next_multiple_of(thickness);
        let slice = |pitch: u32, rows: u32| {
            u64::from(pitch) * u64::from(rows) * u64::from(self.element_bytes)
        };
        let mut macro_tiled = false;
        // What the pitch grows by until a slice is aligned.
        let mut step = MICRO_TILE;
        match self.mode.arrangement {
            Arrangement::Linear { aligned } => {
                step = if aligned {
                    MICRO_TILE.max(64 / self.element_bytes)
                } else {
                    0
                };
            }
            Arrangement::Macro { split } => {
                let tile = MacroTile::new(self.element_bytes, split);
                macro_tiled = level == 0 || (pitch >= tile.width && rows >= tile.height);
                if macro_tiled {
                    (pitch, rows) = (
                        pitch.next_multiple_of(tile.width),
                        rows.next_multiple_of(tile.height),
                    );
                    step = 0;
                }
            }
            // `layout` takes these to `swizzled_layout`.
            Arrangement::Micro | Arrangement::Swizzled { .. } => {}
        }
        if !matches!(self.mode.arrangement, Arrangement::Linear { .. }) {
            rows = rows.next_multiple_of(MICRO_TILE);
        }
        if step != 0 {
            pitch = pitch.next_multiple_of(step);
            // A linear slice is at least 64 elements, however large they are.
            let linear = matches!(self.mode.arrangement, Arrangement::Linear { .. });
            let alignment = match linear {
                true => SLICE_ALIGNMENT.max(64 * u64::from(self.element_bytes)),
                false => SLICE_ALIGNMENT,
            };
            while !(slice(pitch, rows) * u64::from(thickness)).is_multiple_of(alignment) {
                pitch += step;
            }
        }
        let placed = Level {
            columns: shown(self.width).div_ceil(self.block),
            rows: shown(self.height).div_ceil(self.block),
            slices: shown(self.depth) * self.layers,
            pitch,
            macro_tiled,
            offset,
            slice_bytes: slice(pitch, rows),
            layer_bytes: slice(pitch, rows) * u64::from(thickness),
            tail: [0; 2],
        };
        (placed, depth * pad(self.layers))
    }

    /// The pipe and bank swizzle in `address`, and the address without it. Only a 2D mode has
    /// one; which levels below macro tiles would share it is not known, so that is refused.
    pub fn split_swizzle(&self, address: u64) -> Result<(u64, u32), Error> {
        if let Arrangement::Swizzled { mode } = self.mode.arrangement {
            let xor = super::Swizzle::address_xor(mode, address);
            return Ok((address - xor, u32::try_from(xor).unwrap_or_default()));
        }
        let Arrangement::Macro { split } = self.mode.arrangement else {
            return Ok((address, 0));
        };
        let mask = MacroTile::new(self.element_bytes, split).swizzle_mask();
        let swizzle = address >> PIPE_INTERLEAVE_BITS & mask;
        if swizzle != 0 && self.levels > 1 {
            return Err(Error::Unsupported(format!(
                "a 2D-tiled surface with levels and pipe and bank swizzle {swizzle:#x} at \
                 {address:#x}"
            )));
        }
        Ok((
            address & !(mask << PIPE_INTERLEAVE_BITS),
            u32::try_from(swizzle).unwrap_or_default(),
        ))
    }

    /// A level's shown elements, slice after slice as tight rows, out of the surface's bytes.
    pub fn read_level(&self, bytes: &[u8], level: &Level, swizzle: u32) -> Result<Vec<u8>, Error> {
        if let Arrangement::Swizzled { mode } = self.mode.arrangement {
            return self.read_swizzled(bytes, level, (mode, swizzle));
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
}
