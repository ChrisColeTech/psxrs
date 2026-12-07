//! A PS5 T#'s type, levels and layers (words 3 to 5). What has no rule is refused by name.
//!
//! reference-matched, the same in both: rps5e `ps5gpu/src/pipeline/sharps.rs:138-162` and
//! AnyPS5 `Graphics/src/GuestTextureResource.cpp:200-210,296-332`:
//! - word 3: the first and last level shown, bits 12-15 and 16-19; word 5 bits 4-7: the last
//!   level the surface holds (`MAX_MIP`). A view may name levels past it, which the hardware
//!   never reads: it ends at the surface's last (AnyPS5 `:286-288`);
//! - word 4 bits 0-12: a volume's depth less one, or an array's last layer; bits 16-28 the
//!   first layer shown; word 5 bits 0-3, an array pitch, must be 0;
//! - a 1D image or 1D array is one texel high; a 1D or 2D image has no depth or first layer;
//! - a cube is an array of its faces, at least six from its first; a multisampled 2D image
//!   (14) names its samples' log2 in its last level, which its last mip repeats, and is of
//!   its own kind (`resource_textures.rs`), as a plain 2D image when its levels are all 0.

use crate::constants::tiling::*;

/// Word 4: a volume's depth less one or an array's last layer, and the first layer shown.
const DEPTH_BITS: u32 = 0x1fff;
const BASE_LAYER_SHIFT: u32 = 16;
/// Word 5: the array pitch and the last level the surface holds.
const ARRAY_PITCH: u32 = 0xf;
const MAX_MIP_SHIFT: u32 = 4;
/// What else word 4 holds (a linear pitch, a BC swizzle), which isn't read.
pub(super) const FOURTH_OTHERS: u32 = !(DEPTH_BITS | DEPTH_BITS << BASE_LAYER_SHIFT);
/// The bits of word 5 this file reads.
pub(super) const FIFTH_READ: u32 = ARRAY_PITCH | 0xf << MAX_MIP_SHIFT;

/// The parts of the descriptor's `Texture` these words give.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Shape {
    pub kind: u32,
    /// A volume's slices or an array's layers; 1 otherwise.
    pub depth: u32,
    pub layers: (u32, u32),
    pub levels: (u32, u32),
    /// The levels the surface holds.
    pub held: u32,
}

pub(super) fn shape(words: [u32; 8], height: u32) -> Result<Shape, String> {
    let refuse = |what: &str| Err(format!("a texture {what}, with the words {words:08x?}"));
    let kind = words[3] >> 28;
    let (field, base) = (
        words[4] & DEPTH_BITS,
        words[4] >> BASE_LAYER_SHIFT & DEPTH_BITS,
    );
    if words[5] & ARRAY_PITCH != 0 {
        return refuse("with an array pitch");
    }
    let held = (words[5] >> MAX_MIP_SHIFT & 0xf) + 1;
    let (first, last) = (words[3] >> 12 & 0xf, words[3] >> 16 & 0xf);
    // A multisampled image holds its sample count's log2 in its last level and its last
    // mip; one whose levels are all 0 is a plain 2D image (AnyPS5 `:284-290`).
    let kind = match kind {
        IMAGE_2D_MSAA if (first, last, held) == (0, 0, 1) => IMAGE_2D,
        other => other,
    };
    if matches!(kind, IMAGE_2D_MSAA | IMAGE_2D_MSAA_ARRAY) {
        let samples = (first == 0 && last + 1 == held && (1..=4).contains(&last)).then_some(last);
        if kind == IMAGE_2D_MSAA_ARRAY || samples.is_none() || field != 0 || base != 0 {
            return refuse("multisampled in a form that is not read");
        }
        // Its own kind: no binding reads it, and its memory is not a texture's (`own_shape`).
        return Ok(Shape {
            kind,
            depth: 1,
            layers: (0, 0),
            levels: (0, 0),
            held: 1,
        });
    }
    // A cube is an array of its faces, six at least from its first (AnyPS5 `:330-334`).
    let (kind, field) = match kind {
        IMAGE_CUBE if base > field => return refuse("cube whose first face is past its last"),
        IMAGE_CUBE => (IMAGE_2D_ARRAY, field.max(base + CUBE_FACES - 1)),
        other => (other, field),
    };
    let (depth, layers) = match kind {
        IMAGE_1D | IMAGE_2D if field != 0 || base != 0 => {
            return refuse("of one layer with a depth or a first layer");
        }
        IMAGE_1D | IMAGE_2D => (1, (0, 0)),
        IMAGE_3D if base != 0 => return refuse("volume with a first layer"),
        IMAGE_3D => (field + 1, (0, 0)),
        IMAGE_1D_ARRAY | IMAGE_2D_ARRAY if base > field => {
            return refuse("array whose first layer is past its last");
        }
        IMAGE_1D_ARRAY | IMAGE_2D_ARRAY => (field + 1, (base, field)),
        _ => return refuse(&format!("of type {kind}")),
    };
    if matches!(kind, IMAGE_1D | IMAGE_1D_ARRAY) && height != 1 {
        return refuse("in one dimension that is more than one texel high");
    }
    if first > last || first >= held {
        return refuse("whose first level is past its last or the surface's");
    }
    Ok(Shape {
        kind,
        depth,
        layers,
        levels: (first, last.min(held - 1)),
        held,
    })
}
