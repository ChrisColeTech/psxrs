//! Whether a T# is a render target the device holds: all of it, with the same texels, so the
//! device's image is bound and memory is never read.

use super::descriptors::Image;
use super::surfaces::{Format, Target};

/// The T# number types (UNORM, SNORM, SRGB) a colour target is viewed in whatever its own.
const VIEWED: [u32; 3] = [0, 1, 9];
/// The T# number types UINT and SINT, which read an 8_8_8_8 target's bytes raw (the device
/// views its image in the integer format of its family, `target_views.rs`).
const INTEGERS: [u32; 2] = [4, 5];
const EIGHT_BITS: u32 = 10;
/// The data format of one 32-bit channel.
const THIRTY_TWO_BITS: u32 = 4;

impl Image {
    /// Whether this is all of the target, with the same texels (and its keys, if read
    /// compressed). The number type may differ: the texture unit decodes the target's bits as
    /// the T# says (an SRGB T# over a UNORM target), and the renderer views the target so
    /// (`renderer::textures::target_view`). A colour target's and a T#'s number types are
    /// numbered differently (SRGB is 6 in one and 9 in the other): a T# of the target's data
    /// format reads it in its own number type, or in UNORM, SNORM or SRGB, which the device
    /// views every 8-bit target in. An integer read of a float target is not taken.
    pub fn is(&self, target: &Target) -> bool {
        self.is_read(target, false)
    }

    /// As `is`; `integers` for a binding whose module takes integer texels (a dispatch's, a
    /// kept table's), which may also read an 8_8_8_8 target's bytes raw as UINT or SINT. A
    /// draw's modules sample floats, so an integer view of a target is no texture to it.
    pub fn is_read(&self, target: &Target, integers: bool) -> bool {
        if self.keys != 0 && self.keys != target.layout.htile {
            return false;
        }
        let (texture, layout) = (&self.texture, &target.layout);
        let read_as = texture.number_format;
        let same_texels = match layout.format {
            Format::Color { data, number, .. } => {
                let integer = integers && data == EIGHT_BITS && INTEGERS.contains(&read_as);
                // Four bytes a texel read as one 32-bit integer (the same size class).
                let packed = integer && texture.data_format == THIRTY_TWO_BITS;
                packed
                    || data == texture.data_format
                        && (number == read_as || VIEWED.contains(&read_as) || integer)
            }
            Format::Depth(_) => false,
        };
        let size = (texture.width, texture.height);
        // A target is one layer, and holds the levels its surface does; a T# that holds other
        // levels or shows more layers reads memory past it.
        let levels = texture.levels == layout.levels && texture.last_level < layout.levels;
        same_texels
            && levels
            && texture.last_layer == 0
            && (texture.address, size) == (target.address, (layout.width, layout.height))
            && self.swizzle == layout.swizzle
    }
}
