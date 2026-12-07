//! A colour target's memory as the console lays it out, so that its texels can be put there
//! when the memory is used again (`renderer/gfx10/target_back.rs`), and a display buffer's.
//!
//! reference-matched: the same layouts `Layout::plane` sizes: linear rows of whole 256-byte
//! rows, or 64 KiB render (`_R_X`, mode 27) blocks (`model/tiling/equations.rs`, rps5e
//! `tiling_equations.rs`). A target is placed at a block's start (`renderer/gfx10/color.rs`),
//! so its address carries no pipe and bank XOR.

use super::{COLOR_BLOCKS, Format, LINEAR, Layout, ROW_ALIGNMENT, Rendered, Target};
use crate::constants::tiling::{GFX10_SWIZZLES, LINEAR_GENERAL};
use crate::model::Error;
use crate::model::tiling::{Surface, TileMode};

/// A DCC key that says its block is uncompressed: its texels are in memory as they are.
/// reference-matched: rps5e `ps5gpu/src/dcc.rs:21` (a decompressed surface's keys are 0xff).
pub const UNCOMPRESSED_KEY: u8 = 0xff;
/// The DCC clear code of transparent black. reference-matched: rps5e
/// `ps5gpu/src/render/formats.rs:529`.
pub const CLEAR_ZERO_KEY: u8 = 0x00;

impl Format {
    /// The bytes of one texel of its first plane, by the registers' data format: colour 8 (1),
    /// 16, 8_8 and 5_6_5 (2, 3, 16), 32_32 and 16_16_16_16 (11, 12), 32_32_32_32 (14), depth
    /// Z_16 (1); four for the other colour formats and Z_32_FLOAT.
    pub fn texel_bytes(&self) -> u32 {
        match self {
            Format::Color { data: 1, .. } => 1,
            Format::Color {
                data: 2 | 3 | 16, ..
            }
            | Format::Depth(1) => 2,
            Format::Color { data: 11 | 12, .. } => 8,
            Format::Color { data: 14, .. } => 16,
            _ => 4,
        }
    }
}

/// The texels of a 64 KiB block (`_R_X`, `_Z_X`) of `texel`-byte texels, across and down:
/// a square of 256 for one byte, halved along y, then x, for each doubling. reference-matched:
/// rps5e `tiling_equations.rs` (the 64 KiB block's dimensions by element size).
pub(super) fn block(texel: u32) -> (u64, u64) {
    match texel {
        1 => (256, 256),
        2 => (256, 128),
        8 => (128, 64),
        16 => (64, 64),
        _ => (128, 128),
    }
}

impl Target {
    /// Its texels' layout in memory, every level: a colour target's, one, four or eight bytes a
    /// texel. A depth target, or another swizzle mode, is refused by name.
    pub fn surface(&self) -> Result<Surface, Error> {
        let Layout {
            width,
            height,
            swizzle,
            format,
            levels,
            ..
        } = self.layout;
        let Format::Color { .. } = format else {
            let text = format!("putting the depth target at {:#x} in memory", self.address);
            return Err(Error::Unsupported(text));
        };
        let element_bytes = format.texel_bytes();
        let (index, pitch) = match swizzle {
            LINEAR => {
                let row =
                    (u64::from(width) * u64::from(element_bytes)).next_multiple_of(ROW_ALIGNMENT);
                let pitch = u32::try_from(row / u64::from(element_bytes));
                let pitch = pitch.map_err(|_| Error::Request(format!("{self:?}: its pitch")))?;
                (LINEAR_GENERAL, pitch)
            }
            COLOR_BLOCKS => (GFX10_SWIZZLES + COLOR_BLOCKS, width),
            other => {
                let text = format!("the target at {:#x} in swizzle mode {other}", self.address);
                return Err(Error::Unsupported(text));
            }
        };
        Ok(Surface {
            mode: TileMode::from_index(index)?,
            element_bytes,
            block: 1,
            width,
            height,
            pitch,
            depth: 1,
            layers: 1,
            levels,
            padded: false,
        })
    }

    /// A colour target's DCC keys, every level's: the address and the bytes. `None` without
    /// them.
    pub fn keys(&self) -> Option<(u64, u64)> {
        let [.., keys] = self.ranges();
        let color = matches!(self.layout.format, Format::Color { .. });
        (color && keys.1 != 0).then_some(keys)
    }
}

impl Rendered {
    /// The drawn colour target that the memory is in, if any.
    pub fn color_in(&self, address: u64, bytes: u64) -> Option<Target> {
        let found = self.targets.iter().find(|target| {
            matches!(target.layout.format, Format::Color { .. })
                && target.overlaps((address, bytes))
        });
        found.copied()
    }

    /// The target at `address` is drawn into no longer: its memory holds its texels.
    pub fn forget(&mut self, address: u64) {
        self.targets.retain(|target| target.address != address);
        self.stencil_synced.retain(|at| *at != address);
        self.changes += 1;
    }

    /// As `check_memory`, for a display buffer of this size: colour blocks, four-byte texels.
    pub fn check_display(&self, address: u64, width: u32, height: u32) -> Result<(), String> {
        let layout = Layout {
            width,
            height,
            swizzle: COLOR_BLOCKS,
            format: Format::Color {
                data: 0,
                number: 0,
                order: 0,
            },
            htile: 0,
            stencil: 0,
            levels: 1,
            level: 0,
        };
        self.check_memory(address, layout.plane(4))
    }
}
