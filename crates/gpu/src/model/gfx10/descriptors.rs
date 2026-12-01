//! The gfx10 (PS5) texture and sampler descriptors, read out as plain values. Only the forms
//! below are taken. Any other is refused with its words.
//!
//! reference-matched, the same in both: rps5e `ps5gpu/src/pipeline/sharps.rs:111-163,580-690`
//! and AnyPS5 `Graphics/src/GuestTextureResource.cpp:75-82,191-225`,
//! `GuestSamplerResource.cpp:62-91`.
//! - **T#:** the address is 40 bits, in units of 256 bytes; the format is in bits 20-28 of word
//!   1 and the least level in bits 8-19; the width less one is bits 30-31 of word 1 and then
//!   0-11 of word 2, and the height less one is bits 14-27. Word 3 has the channel selects, the
//!   first and last level, the swizzle mode in bits 20-24 and the type in 28-31. Words 4 to 7
//!   have the layers, the last level of the surface, and compression data. **Neither reads
//!   bits 20-22 of word 5,** which the title sets.
//! - **S#:** every field the PS4's sampler has is in the same place, so `Sampler` reads it. The
//!   bits that only gfx10 uses must be 0.

use super::surfaces::{Format, LINEAR, ROW_ALIGNMENT, Target};
use crate::constants::tiling::LINEAR_GENERAL;
use crate::model::descriptors::{Sampler, Texture};

/// The formats taken, each with the data format and number type that the PS4's descriptors and
/// both consoles' colour targets have for the same texels, and a texel's bytes. They are
/// `8_UNORM` and `8_8_8_8_UNORM` (red in the first byte; a target has it in either order).
/// reference-matched for format 1: rps5e `ps5gpu/src/pipeline/sharps.rs:314`, AnyPS5
/// `Graphics/include/VertexInput.hpp:42` (its vertex formats have the same numbers).
const FORMATS: [(u32, (u32, u32), u32); 2] = [(1, (1, 0), 1), (56, (10, 0), 4)];
const TYPE_2D: u32 = 9;
/// What neither reference reads, in word 5.
const UNREAD: u32 = 7 << 20;

/// The least level, and the bits around the width and the height.
const FIRST_BITS: [u32; 2] = [0xfff << 8, 3 << 12 | 0xf << 28];
/// The levels, and the block swizzle of a compressed format.
const THIRD_BITS: u32 = 0xff << 12 | 7 << 25;

/// Clamp modes and the anisotropy ratio; levels; the bias and the four filters.
const SAMPLER_BITS: [u32; 4] = [0xfff, 0xff_ffff, 0x0ff0_3fff, 0];

/// A 2D texture of one level and one layer, uncompressed, as the renderer's own descriptor,
/// with its swizzle mode.
#[derive(Clone, Copy, Debug)]
pub struct Image {
    pub texture: Texture,
    pub swizzle: u32,
    /// The bytes of one texel.
    texel: u32,
}

impl Image {
    pub fn from_words(words: [u32; 8]) -> Result<Self, String> {
        let [low, second, size, third, rest @ ..] = words;
        let other = second & FIRST_BITS[0] | size & FIRST_BITS[1] | third & THIRD_BITS;
        let rest = [rest[0], rest[1] & !UNREAD, rest[2], rest[3]];
        let format = second >> 20 & 0x1ff;
        let known = FORMATS.iter().find(|known| known.0 == format);
        let taken = other == 0 && rest == [0; 4] && third >> 28 == TYPE_2D;
        let Some((_, (data, number), texel)) = known.filter(|_| taken) else {
            return Err(format!("a texture with the words {words:08x?}"));
        };
        let width = (second >> 30 | (size & 0xfff) << 2) + 1;
        let select = |index: u32| third >> (index * 3) & 7;
        let texture = Texture {
            address: (u64::from(low) | u64::from(second & 0xff) << 32) << 8,
            width,
            height: (size >> 14 & 0x3fff) + 1,
            pitch: width,
            data_format: *data,
            number_format: *number,
            channels: [select(0), select(1), select(2), select(3)],
            base_level: 0,
            last_level: 0,
            least_level: 0,
            // The PS4's, which nothing reads for a texture over a target (`in_memory`).
            tile_mode: 0,
            padded: false,
            kind: TYPE_2D,
            depth: 1,
            base_layer: 0,
            last_layer: 0,
            neo: false,
        };
        let swizzle = third >> 20 & 0x1f;
        Ok(Self {
            texture,
            swizzle,
            texel: *texel,
        })
    }

    /// The texture as linear rows in memory, for the PS4's texture code: its general linear
    /// mode has the same rows when the pitch is this one. **A row is padded to 256 bytes.**
    /// Word 4, which could give another pitch, is 0 here. reference-matched, the same in both:
    /// rps5e `ps5gpu/src/tiling_layout.rs:143-168` (`linear_mips`), AnyPS5
    /// `TextureTiling.cpp:26-28,166-200` (`FillLinearMipLayout`).
    pub fn in_memory(&self) -> Result<Texture, String> {
        if self.swizzle != LINEAR {
            return Err(format!(
                "a texture in memory at {:#x} with swizzle mode {}, which isn't linear",
                self.texture.address, self.swizzle
            ));
        }
        // What a select of a channel that the format doesn't have reads wasn't looked into.
        let channels = self.texture.channels;
        if self.texel == 1 && channels.iter().any(|select| *select > 4) {
            return Err(format!(
                "a texture in memory at {:#x} of one channel, with the selects {channels:?}",
                self.texture.address
            ));
        }
        let row = u64::from(self.texture.width * self.texel).next_multiple_of(ROW_ALIGNMENT);
        Ok(Texture {
            pitch: u32::try_from(row).unwrap_or(u32::MAX) / self.texel,
            tile_mode: LINEAR_GENERAL,
            ..self.texture
        })
    }

    /// Whether this is all of the target, with the same texels.
    pub fn is(&self, target: &Target) -> bool {
        let (texture, layout) = (&self.texture, &target.layout);
        let same_texels = match layout.format {
            Format::Color { data, number, .. } => {
                (data, number) == (texture.data_format, texture.number_format)
            }
            Format::Depth(_) => false,
        };
        let size = (texture.width, texture.height);
        same_texels
            && (texture.address, size) == (target.address, (layout.width, layout.height))
            && self.swizzle == layout.swizzle
    }
}

pub fn sampler(words: [u32; 4]) -> Result<Sampler, String> {
    let mut others = words.iter().zip(SAMPLER_BITS);
    match others.any(|(word, bits)| word & !bits != 0) {
        true => Err(format!("a sampler with the words {words:08x?}")),
        false => Ok(Sampler::from_words(words)),
    }
}
