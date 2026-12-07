//! Two image bindings that are views of different mip levels of one surface. Their memory
//! ranges are the spans of their levels in the surface's layout, and small levels share the
//! tiles of its tail, so the ranges can overlap by the dword. No texel is in two levels, so the
//! accesses of such views never meet: a mip-chain downsample stores each level through a view
//! of its own (GTA VI's `60711e70`, run p17: the source at level 3, the targets at 4 to 7).

use super::dispatch_descriptors::Descriptors;
use crate::constants::IMAGE_DESCRIPTOR_DWORDS;

/// A T#'s word 3: the first level at bits 12 to 15, the last at bits 16 to 19.
const LEVELS_MASK: u32 = 0xff << 12;
const BASE_SHIFT: u32 = 12;
const LAST_SHIFT: u32 = 16;

const _: () = assert!(IMAGE_DESCRIPTOR_DWORDS == 8);

/// The level a T# shows, when it shows one alone.
fn one_level(words: &[u32; 8]) -> Option<u32> {
    let (base, last) = (
        (words[3] >> BASE_SHIFT) & 0xf,
        (words[3] >> LAST_SHIFT) & 0xf,
    );
    (base == last).then_some(base)
}

impl Descriptors {
    /// Whether bindings `first` and `second` are T#s of one surface (the same address, size,
    /// format, type, selects and layout; the DCC words 6 and 7 aren't compared: they say how
    /// texels are packed, not which are meant) that each show one level, and not the same.
    pub(super) fn levels_apart(&self, first: u32, second: u32) -> bool {
        let words = |binding| {
            let found = self.images.iter().find(|it| it.0 == binding);
            found.map(|it| it.1)
        };
        let (Some(a), Some(b)) = (words(first), words(second)) else {
            return false;
        };
        let same = [0, 1, 2, 4, 5].iter().all(|word| a[*word] == b[*word])
            && a[3] & !LEVELS_MASK == b[3] & !LEVELS_MASK;
        match (one_level(&a), one_level(&b)) {
            (Some(a), Some(b)) => same && a != b,
            _ => false,
        }
    }
}
