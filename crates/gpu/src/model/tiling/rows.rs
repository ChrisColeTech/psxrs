//! The PS5's linear surfaces (gfx10 swizzle mode 0): every row is padded to 256 bytes and the
//! levels follow from the smallest to level 0. A volume's slice or an array's layer is a slab
//! that holds the whole chain, as in a swizzle mode's layout (`mips.rs`); a block-compressed
//! format's rows are rows of blocks.
//!
//! reference-matched: AnyPS5 `TextureTiling.cpp:170-203` (`FillLinearMipLayout`: a level's
//! blocks round up on each shift, its rows pad to `256 / element bytes`, levels from the
//! smallest at offset 0), `:383-445` (a linear volume is a slab to a slice, as an array is) and
//! rps5e `ps5gpu/src/tiling_layout.rs:143-168` (`linear_mips`).

use super::{Level, Surface, SurfaceLayout};
use crate::constants::tiling::ROW_BYTES;
use crate::model::Error;

impl Surface {
    /// Every level's place in linear rows.
    pub(super) fn rows_layout(&self) -> SurfaceLayout {
        let align = (ROW_BYTES / self.element_bytes).max(1);
        let sides = [self.width, self.height].map(|it| it.div_ceil(self.block));
        let mut offset = 0;
        let mut levels = Vec::with_capacity(self.levels as usize);
        for level in (0..self.levels).rev() {
            let shown = |size: u32| (size >> level).max(1).div_ceil(self.block);
            let up = |size: u32| size.div_ceil(1 << level).max(1);
            let pitch = up(sides[0]).next_multiple_of(align);
            let bytes = u64::from(pitch) * u64::from(up(sides[1])) * u64::from(self.element_bytes);
            levels.push(Level {
                columns: shown(self.width),
                rows: shown(self.height),
                slices: (self.depth >> level).max(1) * self.layers,
                pitch,
                macro_tiled: false,
                offset,
                slice_bytes: bytes,
                layer_bytes: 0,
                tail: [0; 2],
            });
            offset += bytes;
        }
        levels.reverse();
        for level in &mut levels {
            level.layer_bytes = offset;
        }
        let slabs = u64::from(self.depth) * u64::from(self.layers);
        SurfaceLayout {
            levels,
            bytes: offset * slabs,
        }
    }

    /// The byte offset from the level's start of the element at `at` (x, y, slice).
    pub(super) fn rows_offset(&self, level: &Level, at: [u32; 3]) -> u64 {
        let [x, y, slice] = at;
        let row = u64::from(y) * u64::from(level.pitch) + u64::from(x);
        u64::from(slice) * level.layer_bytes + row * u64::from(self.element_bytes)
    }

    /// As `read_level`, in linear rows: a row is one copy.
    pub(super) fn read_rows(&self, bytes: &[u8], level: &Level) -> Result<Vec<u8>, Error> {
        let size = self.element_bytes as usize;
        let row = level.columns as usize * size;
        let mut out = Vec::with_capacity(row * level.rows as usize * level.slices as usize);
        for slice in 0..level.slices {
            for y in 0..level.rows {
                let at = self.rows_offset(level, [0, y, slice]) + level.offset;
                let place = usize::try_from(at).unwrap_or(usize::MAX);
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
