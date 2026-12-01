//! A 2D mode's macro tile: its size, and the pipe and bank of each micro tile in it.
//! reference-matched: shadPS4Plus `video_core/amdgpu/tiling.cpp:531-558` (the macro mode by the
//! bytes of a tile's split), `host_shaders/tiling.comp:241-332` (the pipe and bank bits, the
//! rotation by slice and by split, the swizzle from the address) and `:359-390` (the sizes).

use crate::constants::tiling::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MacroTile {
    /// In elements.
    pub width: u32,
    pub height: u32,
    /// The bytes of one micro tile's part in one split.
    pub split_bytes: u32,
    /// How many parts a micro tile is split into.
    pub splits: u32,
    pub bank_height: u32,
    pub banks: u32,
}

fn bit(value: u32, index: u32) -> u32 {
    value >> index & 1
}

impl MacroTile {
    /// The macro tile of `element_bytes` (a power of two up to 16) split at `split` bytes.
    pub fn new(element_bytes: u32, split: Option<u32>) -> Self {
        let tile_bytes = element_bytes * MICRO_TILE * MICRO_TILE;
        let split_bytes = tile_bytes.min(split.unwrap_or(DRAM_ROW));
        let mode = (split_bytes / 64).ilog2() as usize;
        let (bank_height, banks, aspect) = MACRO_MODES[mode.min(MACRO_MODES.len() - 1)];
        Self {
            width: MICRO_TILE * PIPES * aspect,
            height: MICRO_TILE * bank_height * banks / aspect,
            split_bytes,
            splits: tile_bytes / split_bytes,
            bank_height,
            banks,
        }
    }

    /// The bytes of one pipe and bank's share of a macro tile.
    pub fn share(&self) -> u64 {
        u64::from(self.split_bytes) * u64::from(self.bank_height)
    }

    /// The part of an address (in units of 256 bytes) that is its pipe and bank swizzle.
    pub fn swizzle_mask(&self) -> u64 {
        u64::from(PIPES * self.banks - 1)
    }

    pub fn pipe(&self, tile_x: u32, tile_y: u32, swizzle: u32) -> u32 {
        let low = bit(tile_x, 0) ^ bit(tile_y, 0) ^ bit(tile_x, 1);
        let middle = bit(tile_x, 1) ^ bit(tile_y, 1);
        let high = bit(tile_x, 2) ^ bit(tile_y, 2);
        (low | middle << 1 | high << 2) ^ swizzle & (PIPES - 1)
    }

    /// The bank of the micro tile at (`tile_x`, `tile_y`) in `slice`, for its part `split`.
    pub fn bank(&self, tile: (u32, u32), slice: u32, split: u32, swizzle: u32) -> u32 {
        let (x, y) = (tile.0 / PIPES, tile.1 / self.bank_height);
        let bank = if self.banks == 16 {
            bit(x, 0) ^ bit(y, 3)
                | (bit(x, 1) ^ bit(y, 2) ^ bit(y, 3)) << 1
                | (bit(x, 2) ^ bit(y, 1)) << 2
                | (bit(x, 3) ^ bit(y, 0)) << 3
        } else {
            bit(x, 0) ^ bit(y, 2)
                | (bit(x, 1) ^ bit(y, 1) ^ bit(y, 2)) << 1
                | (bit(x, 2) ^ bit(y, 0)) << 2
        };
        let by_slice = swizzle / PIPES + (self.banks / 2 - 1) * slice;
        let by_split = (self.banks / 2 + 1) * split;
        (bank ^ by_slice ^ by_split) & (self.banks - 1)
    }
}
