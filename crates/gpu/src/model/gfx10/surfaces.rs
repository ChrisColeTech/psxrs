//! The memory a PS5 render target covers, and which targets have been drawn into. A target is a
//! device image, known by its address and its layout. **Its guest memory is not written by its
//! draws, so it does not hold what was drawn:** a use of a colour target's memory first puts
//! its texels there (`memory.rs`, `renderer/gfx10/target_back.rs`); any other use of a depth
//! target's, or of part of a target as another target, is refused by name.
//!
//! A surface may hold levels (a mip chain, `levels.rs`); a draw draws into one of them. Each
//! level drawn into is recorded as its own target, with the surface's layout and that level,
//! covering that level's memory (texels, stencil, compression data): a level nothing drew into
//! still holds what memory holds.
//!
//! reference-matched: rps5e `ps5gpu/src/tiling.rs:231-241` (linear rows; whole 64 KiB blocks)
//! and AnyPS5 `Execution/src/DisplayBuffer.cpp:147-148` (a four-byte block is 128 x 128).
//! rps5e does not pad a linear row; this takes whole 256-byte rows, so a range can only be
//! larger than rps5e's: that can refuse a use next to a target, never allow one inside it.

use super::stored_images::StoredImages;

mod level_memory;
mod levels;
mod memory;
mod stencil;
pub use memory::{CLEAR_ZERO_KEY, UNCOMPRESSED_KEY};

/// Swizzle modes: linear rows, and the 64 KiB blocks of depth and of colour.
pub const LINEAR: u32 = 0;
pub const DEPTH_BLOCKS: u32 = 24;
pub const COLOR_BLOCKS: u32 = 27;
pub const BLOCK_BYTES: u64 = 0x1_0000;
pub const ROW_ALIGNMENT: u64 = 256;

/// What a target's texels are. The numbers are the registers' own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    Color { data: u32, number: u32, order: u32 },
    Depth(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Layout {
    /// The size of level 0.
    pub width: u32,
    pub height: u32,
    pub swizzle: u32,
    pub format: Format,
    /// The compression data's address: a depth surface's HTILE, a colour target's DCC keys; 0
    /// for none. With levels, of the whole chain (`levels.rs`).
    pub htile: u64,
    /// A depth surface's stencil plane; 0 for none, and for colour.
    pub stencil: u64,
    /// The levels the surface holds, at least 1, and the one drawn into.
    pub levels: u32,
    pub level: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Target {
    pub address: u64,
    pub layout: Layout,
}

impl Target {
    /// The memory its drawn level covers: of its first plane, of its stencil plane and of its
    /// compression data. The last two are empty without one. With one level, all of each.
    fn ranges(&self) -> [(u64, u64); 3] {
        let Layout { stencil, level, .. } = self.layout;
        let place = |base: u64, texel: u32| match base {
            0 => (0, 0),
            _ => {
                let (offset, bytes) = self.layout.level_plane(texel, level);
                (base.saturating_add(offset), bytes)
            }
        };
        let texel = self.layout.format.texel_bytes();
        let metadata = self.level_metadata(level).unwrap_or_default();
        [place(self.address, texel), place(stencil, 1), metadata]
    }

    /// Whether a display buffer of this size shows the target: one level, four bytes in the
    /// display's order (`blue_first`: blue, green, red, alpha; otherwise red, green, blue,
    /// alpha) in colour blocks, as the only display buffers that can be registered are.
    pub fn shows(&self, width: u32, height: u32, blue_first: bool) -> bool {
        let order = u32::from(blue_first);
        let ordered =
            matches!(self.layout.format, Format::Color { order: found, .. } if found == order);
        let size = (self.layout.width, self.layout.height);
        let one = self.layout.levels == 1;
        ordered && one && self.layout.swizzle == COLOR_BLOCKS && size == (width, height)
    }

    fn overlaps(&self, (address, bytes): (u64, u64)) -> bool {
        let meets = |(start, size): (u64, u64)| {
            let (end, other) = (start.saturating_add(size), address.saturating_add(bytes));
            size != 0 && bytes != 0 && start < other && address < end
        };
        self.ranges().into_iter().any(meets)
    }
}

/// The targets drawn into, in first-draw order (one for each level drawn), and the images
/// dispatches stored to (kept so).
#[derive(Debug, Default)]
pub struct Rendered {
    targets: Vec<Target>,
    pub stored: StoredImages,
    /// The depth targets a draw wrote depth into: their HTILE in memory is not the console's.
    pub depth_written: Vec<u64>,
    /// The depth targets whose stencil plane's memory holds what was drawn (`stencil.rs`).
    pub stencil_synced: Vec<u64>,
    /// Counts the targets added and forgotten: a kept table looks again at its T#s when it
    /// changes (`renderer/kept_tables.rs`).
    pub changes: u64,
}

impl Rendered {
    /// The target drawn into at exactly this address (its first level drawn).
    pub fn at(&self, address: u64) -> Option<&Target> {
        self.targets.iter().find(|target| target.address == address)
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    /// Why the memory must not be used: it is in a target that has been drawn into, or in an
    /// image a dispatch stored to.
    pub fn check_memory(&self, address: u64, bytes: u64) -> Result<(), String> {
        let overlaps = |target: &&Target| target.overlaps((address, bytes));
        if let Some(image) = self.stored.overlapping(address, bytes) {
            let (at, size) = (image.address(), image.bytes);
            return Err(format!(
                "{bytes:#x} bytes at {address:#x} are in the image at {at:#x} ({size:#x} bytes) \
                 that a dispatch stored to, whose memory does not hold what was stored"
            ));
        }
        match self.targets.iter().find(overlaps) {
            None => Ok(()),
            Some(target) if self.stencil_holds(target, (address, bytes)) => Ok(()),
            Some(target) => Err(format!(
                "{bytes:#x} bytes at {address:#x} are in the render target at {:#x}, whose \
                 memory does not hold what was drawn",
                target.address
            )),
        }
    }

    /// Whether the target may be drawn into: it is new, another level of a surface drawn
    /// into, or just as it was. Answers whether this level is new.
    pub fn check(&self, target: &Target) -> Result<bool, String> {
        for known in &self.targets {
            if known == target {
                return Ok(false);
            }
            if known.address == target.address {
                if known.layout.same_surface(&target.layout) {
                    continue;
                }
                return Err(format!(
                    "the render target at {:#x} as {:?}; it was drawn into as {:?}",
                    target.address, target.layout, known.layout
                ));
            }
            if target.ranges().into_iter().any(|part| known.overlaps(part)) {
                return Err(format!(
                    "the render target at {:#x} overlaps the one at {:#x}",
                    target.address, known.address
                ));
            }
        }
        Ok(true)
    }

    /// Records a draw into the target, which `check` has accepted.
    pub fn add(&mut self, target: Target) {
        self.stencil_synced.retain(|at| *at != target.address);
        if !self.targets.contains(&target) {
            self.targets.push(target);
            self.changes += 1;
        }
    }

    /// The levels of the surface at `address` that something has drawn into or filled.
    pub fn drawn_levels(&self, address: u64) -> Vec<u32> {
        let found = self
            .targets
            .iter()
            .filter(|target| target.address == address);
        found.map(|target| target.layout.level).collect()
    }
}
