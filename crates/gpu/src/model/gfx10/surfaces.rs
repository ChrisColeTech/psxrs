//! The memory a PS5 render target covers, and which targets have been drawn into. A target is a
//! device image, known by its address and its layout. **Its guest memory is not written by its
//! draws, so it does not hold what was drawn:** a use of a colour target's memory first puts
//! its texels there (`memory.rs`, `renderer/gfx10/target_back.rs`); any other use of a depth
//! target's, or of part of a target as another target, is refused by name.
//!
//! reference-matched: rps5e `ps5gpu/src/tiling.rs:231-241` (linear rows; whole 64 KiB blocks)
//! and AnyPS5 `Execution/src/DisplayBuffer.cpp:147-148` (a four-byte block is 128 x 128).
//! rps5e does not pad a linear row; this takes whole 256-byte rows, so a range can only be
//! larger than rps5e's: that can refuse a use next to a target, never allow one inside it.

use super::stored_images::StoredImages;

mod memory;
pub use memory::{CLEAR_ZERO_KEY, UNCOMPRESSED_KEY};

/// Swizzle modes: linear rows, and the 64 KiB blocks of depth and of colour.
pub const LINEAR: u32 = 0;
pub const DEPTH_BLOCKS: u32 = 24;
pub const COLOR_BLOCKS: u32 = 27;
pub const BLOCK_BYTES: u64 = 0x1_0000;
pub const ROW_ALIGNMENT: u64 = 256;
/// An HTILE block's texels and bytes. reference-matched, the same in both: rps5e
/// `ps5gpu/src/backend.rs:608` (`htile_metadata_bytes`), AnyPS5 `DepthSurface.cpp:5019`.
const HTILE_TEXELS: (u32, u32) = (1024, 512);
const HTILE_BLOCK_BYTES: u64 = 0x8000;
const DCC_TEXELS: (u32, u32) = (512, 512);
const DCC_BLOCK_BYTES: u64 = 0x1000;

/// What a target's texels are. The numbers are the registers' own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    Color { data: u32, number: u32, order: u32 },
    Depth(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Layout {
    pub width: u32,
    pub height: u32,
    pub swizzle: u32,
    pub format: Format,
    /// The compression data's address: a depth surface's HTILE, a colour target's DCC keys; 0
    /// for none.
    pub htile: u64,
    /// A depth surface's stencil plane; 0 for none, and for colour.
    pub stencil: u64,
}

impl Layout {
    /// The bytes one plane of texels of this size covers: 4, or 1 (stencil, 8-bit colour).
    fn plane(&self, texel: u32) -> u64 {
        let (width, height) = (u64::from(self.width), u64::from(self.height));
        if self.swizzle == LINEAR {
            return (width * u64::from(texel)).next_multiple_of(ROW_ALIGNMENT) * height;
        }
        let side = if texel == 4 { 128 } else { 256 };
        width.div_ceil(side) * height.div_ceil(side) * BLOCK_BYTES
    }

    /// The bytes of its first plane of four-byte texels.
    pub fn color_bytes(&self) -> u64 {
        self.plane(4)
    }

    /// The compression data's bytes: a DCC key block is 4 KiB for 512 x 512 four-byte texels.
    /// reference-matched: rps5e `ps5gpu/src/render/mod.rs:522-534` (`dcc_slice_bytes`).
    pub fn htile_bytes(&self) -> u64 {
        let ((width, height), block) = match self.format {
            Format::Color { .. } => (DCC_TEXELS, DCC_BLOCK_BYTES),
            Format::Depth(_) => (HTILE_TEXELS, HTILE_BLOCK_BYTES),
        };
        let blocks = self.width.div_ceil(width) * self.height.div_ceil(height);
        u64::from(blocks) * block
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Target {
    pub address: u64,
    pub layout: Layout,
}

impl Target {
    /// The memory it covers: its first plane, its stencil plane and its HTILE. The last two
    /// are empty without one.
    fn ranges(&self) -> [(u64, u64); 3] {
        let present = |address: u64, bytes: u64| (address, if address == 0 { 0 } else { bytes });
        let Layout { stencil, htile, .. } = self.layout;
        let one = matches!(self.layout.format, Format::Color { data: 1, .. });
        [
            (self.address, self.layout.plane(if one { 1 } else { 4 })),
            present(stencil, self.layout.plane(1)),
            present(htile, self.layout.htile_bytes()),
        ]
    }

    /// The bytes of its stencil plane; 0 without one.
    pub fn stencil_bytes(&self) -> u64 {
        let [_, (_, bytes), _] = self.ranges();
        bytes
    }

    /// Its HTILE: the address and the bytes. `None` without one, and for colour.
    pub fn htile(&self) -> Option<(u64, u64)> {
        let [.., htile] = self.ranges();
        let depth = matches!(self.layout.format, Format::Depth(_));
        (depth && htile.1 != 0).then_some(htile)
    }

    /// Whether a display buffer of this size shows the target: four bytes in the display's
    /// order (`blue_first`: blue, green, red, alpha; otherwise red, green, blue, alpha) in
    /// colour blocks, as the only display buffers that can be registered are.
    pub fn shows(&self, width: u32, height: u32, blue_first: bool) -> bool {
        let order = u32::from(blue_first);
        let ordered =
            matches!(self.layout.format, Format::Color { order: found, .. } if found == order);
        let size = (self.layout.width, self.layout.height);
        ordered && self.layout.swizzle == COLOR_BLOCKS && size == (width, height)
    }

    fn overlaps(&self, (address, bytes): (u64, u64)) -> bool {
        let meets = |(start, size): (u64, u64)| {
            let (end, other) = (start.saturating_add(size), address.saturating_add(bytes));
            size != 0 && bytes != 0 && start < other && address < end
        };
        self.ranges().into_iter().any(meets)
    }
}

/// The targets drawn into, in first-draw order, and the images dispatches stored to (kept so).
#[derive(Debug, Default)]
pub struct Rendered {
    targets: Vec<Target>,
    pub stored: StoredImages,
    /// The depth targets a draw wrote depth into: their HTILE in memory is not the console's.
    pub depth_written: Vec<u64>,
}

impl Rendered {
    /// The target drawn into at exactly this address.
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
            Some(target) => Err(format!(
                "{bytes:#x} bytes at {address:#x} are in the render target at {:#x}, whose \
                 memory does not hold what was drawn",
                target.address
            )),
        }
    }

    /// Whether the target may be drawn into: it is new, or just as it was. Answers whether it
    /// is new.
    pub fn check(&self, target: &Target) -> Result<bool, String> {
        for known in &self.targets {
            if known == target {
                return Ok(false);
            }
            if known.address == target.address {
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
        if !self.targets.contains(&target) {
            self.targets.push(target);
        }
    }
}
