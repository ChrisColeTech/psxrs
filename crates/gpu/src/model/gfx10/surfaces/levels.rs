//! The memory a target's levels cover. A surface with levels lays them out as any gfx10 chain
//! (`model::tiling`, `mips.rs`): the levels small enough share one block (the mip tail), the
//! others follow from the smallest down, level 0 last. Its compression data (DCC keys, HTILE)
//! is a chain in the same order: one block for the tail, if any, then each level's own blocks,
//! level 0's last.
//!
//! reference-matched: AnyPS5 `Graphics/src/State.cpp:2624-2687` (`CB_COLOR0_VIEW` bits 26-29
//! the level drawn, `CB_COLOR0_ATTRIB2` bits 28-31 the last level held, the drawn level's place
//! and size from the chain), `:494-568` (`DB_Z_INFO` bits 16-19, `DB_DEPTH_VIEW` bits 26-29),
//! `:545-560` (an HTILE level's offset), `DccMetadata.cpp:488-504` (`DccMipKeySlice`,
//! `DccMipKeyOffset`); rps5e `ps5gpu/src/render/mod.rs:1201-1204`.

use super::{COLOR_BLOCKS, DEPTH_BLOCKS, Format, LINEAR, Layout, ROW_ALIGNMENT, memory};
use crate::constants::tiling::GFX10_SWIZZLES;
use crate::model::Error;
use crate::model::tiling::{Surface, TileMode};

/// An HTILE block's texels and bytes. reference-matched, the same in both: rps5e
/// `ps5gpu/src/backend.rs:608` (`htile_metadata_bytes`), AnyPS5 `DepthSurface.cpp:5019`.
const HTILE_TEXELS: (u32, u32) = (1024, 512);
const HTILE_BLOCK_BYTES: u64 = 0x8000;
/// A DCC key block's four-byte texels and bytes (rps5e `render/mod.rs:522-534`).
const DCC_TEXELS: (u32, u32) = (512, 512);
const DCC_BLOCK_BYTES: u64 = 0x1000;

/// A size at a level, rounded up, as the compression data is counted.
fn up(size: u32, level: u32) -> u32 {
    size.div_ceil(1 << level).max(1)
}

impl Layout {
    /// Whether two layouts are of one surface, whatever level each draws into.
    pub fn same_surface(&self, other: &Layout) -> bool {
        Layout { level: 0, ..*self } == Layout { level: 0, ..*other }
    }

    /// The drawn level's width and height, as the device's level has them.
    pub fn drawn(&self) -> (u32, u32) {
        let level = self.level.min(31);
        ((self.width >> level).max(1), (self.height >> level).max(1))
    }

    /// The surface of `texel`-byte elements in its swizzle mode, every level.
    pub fn chain(&self, texel: u32) -> Result<Surface, Error> {
        let mode = match self.swizzle {
            DEPTH_BLOCKS | COLOR_BLOCKS => GFX10_SWIZZLES + self.swizzle,
            other => {
                let text = format!(
                    "a surface of {} levels in swizzle mode {other}",
                    self.levels
                );
                return Err(Error::Unsupported(text));
            }
        };
        Ok(Surface {
            mode: TileMode::from_index(mode)?,
            element_bytes: texel,
            block: 1,
            width: self.width,
            height: self.height,
            pitch: self.width,
            depth: 1,
            layers: 1,
            levels: self.levels,
            padded: false,
        })
    }

    /// Refuses levels this can't lay out: a chain in linear rows or past the size's levels, a
    /// drawn level past the last, a depth or stencil level drawn in the mip tail.
    pub fn check_levels(&self) -> Result<(), Error> {
        if self.level >= self.levels {
            let text = format!(
                "level {} of a surface of {} levels",
                self.level, self.levels
            );
            return Err(Error::Unsupported(text));
        }
        if self.levels == 1 {
            return Ok(());
        }
        let planes: &[u32] = match self.format {
            Format::Color { .. } => &[self.format.texel_bytes()],
            Format::Depth(_) if self.stencil != 0 => &[self.format.texel_bytes(), 1],
            Format::Depth(_) => &[self.format.texel_bytes()],
        };
        for texel in planes {
            let surface = self.chain(*texel)?;
            surface.layout()?;
            let tail = surface.tail_start()?;
            if matches!(self.format, Format::Depth(_)) && self.level >= tail {
                let text = format!(
                    "drawing level {} of {:?}, in its mip tail",
                    self.level, self
                );
                return Err(Error::Unsupported(text));
            }
        }
        Ok(())
    }

    /// The bytes one plane of `texel`-byte texels covers, every level (1 for stencil). A chain
    /// that `check_levels` refuses covers all memory, so nothing may use any.
    pub(super) fn plane(&self, texel: u32) -> u64 {
        let (width, height) = (u64::from(self.width), u64::from(self.height));
        if self.levels > 1 {
            let chain = self.chain(texel).and_then(|surface| surface.layout());
            return chain.map_or(u64::MAX, |layout| layout.bytes);
        }
        if self.swizzle == LINEAR {
            return (width * u64::from(texel)).next_multiple_of(ROW_ALIGNMENT) * height;
        }
        let (across, down) = memory::block(texel);
        width.div_ceil(across) * height.div_ceil(down) * super::BLOCK_BYTES
    }

    /// Where `level` of a plane of `texel`-byte texels starts in it, and its bytes; a level in
    /// the mip tail is the tail's block. One level is the whole plane.
    pub(super) fn level_plane(&self, texel: u32, level: u32) -> (u64, u64) {
        if self.levels == 1 {
            return (0, self.plane(texel));
        }
        let chain = self.chain(texel).and_then(|surface| surface.layout());
        let placed = chain
            .ok()
            .and_then(|layout| layout.levels.get(level as usize).copied());
        placed.map_or((0, u64::MAX), |placed| (placed.offset, placed.slice_bytes))
    }

    /// The bytes of its first plane of four-byte texels.
    pub fn color_bytes(&self) -> u64 {
        self.plane(4)
    }

    /// One level's compression data, and the bytes of a block of it: a DCC key block is 4 KiB
    /// for 1 MiB of texels, 512 across (512 x 512 of four bytes, 512 x 256 of eight; AnyPS5
    /// `DccMipKeySlice`), an HTILE block 32 KiB for 1024 x 512.
    fn level_blocks(&self, level: u32) -> (u64, u64) {
        let ((width, height), block) = match self.format {
            Format::Color { .. } => {
                let rows = DCC_TEXELS.1 * 4 / self.format.texel_bytes();
                ((DCC_TEXELS.0, rows), DCC_BLOCK_BYTES)
            }
            Format::Depth(_) => (HTILE_TEXELS, HTILE_BLOCK_BYTES),
        };
        let across = up(self.width, level).div_ceil(width);
        let down = up(self.height, level).div_ceil(height);
        (u64::from(across) * u64::from(down) * block, block)
    }

    /// The first level in the mip tail of its first plane; `levels` when none is.
    fn tail(&self) -> u32 {
        if self.levels == 1 {
            return 1;
        }
        let chain = self.chain(self.format.texel_bytes());
        let tail = chain.and_then(|surface| surface.tail_start());
        tail.unwrap_or(self.levels)
    }

    /// Where `level`'s compression data starts after the chain's, and its bytes; the levels in
    /// the mip tail share the first block. A level past the last has none.
    pub fn metadata(&self, level: u32) -> (u64, u64) {
        if level >= self.levels {
            return (0, 0);
        }
        let tail = self.tail();
        let (bytes, block) = self.level_blocks(level);
        let first = if tail < self.levels { block } else { 0 };
        if level >= tail {
            return (0, block);
        }
        let above = (level + 1..tail).map(|it| self.level_blocks(it).0);
        (first + above.sum::<u64>(), bytes)
    }

    /// The compression data's bytes, every level.
    pub fn htile_bytes(&self) -> u64 {
        let (offset, bytes) = self.metadata(0);
        offset + bytes
    }
}
