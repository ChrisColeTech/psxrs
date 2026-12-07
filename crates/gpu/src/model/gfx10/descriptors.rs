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

use super::surfaces::{Format, LINEAR, Target};
use crate::constants::tiling::{GFX10_LINEAR, GFX10_SWIZZLES, IMAGE_CUBE};
use crate::model::descriptors::{Sampler, Texture};
use crate::model::texture_format::element;

use super::texture_formats::FORMATS;
use super::texture_shape::{FIFTH_READ, FOURTH_OTHERS, shape};

/// What neither reference reads, in word 5.
const UNREAD: u32 = 7 << 20;
/// Word 6: the DCC fields (block sizes, pipe alignment, compressed writes and reads, the alpha
/// position) and the low byte of the keys' address, which goes on in word 7, in units of 256
/// bytes. reference-matched: AnyPS5 `GuestTextureResource.cpp:217-225`.
const METADATA: u32 = 0xff7f_8000;
const METADATA_COMPRESSED: u32 = 1 << 21;

/// The T# number types (UNORM, SNORM, SRGB) a colour target is viewed in whatever its own.
const VIEWED: [u32; 3] = [0, 1, 9];
/// The T# number types UINT and SINT, which read an 8_8_8_8 target's bytes raw (the device
/// views its image in the integer format of its family, `target_views.rs`).
const INTEGERS: [u32; 2] = [4, 5];
const EIGHT_BITS: u32 = 10;

/// The least level, and the bits around the width and the height.
const FIRST_BITS: [u32; 2] = [0xfff << 8, 3 << 12 | 0xf << 28];
/// The block swizzle of a compressed format.
const THIRD_BITS: u32 = 7 << 25;

/// Clamp modes and the anisotropy ratio; levels; the bias and the four filters; the border
/// colour's type.
const SAMPLER_BITS: [u32; 4] = [0xfff, 0xff_ffff, 0x0ff0_3fff, 0xc000_0000];

/// A 1D or 2D texture, an array of them, or a volume, with its levels (`texture_shape.rs`), as
/// the renderer's own descriptor, with its swizzle mode.
#[derive(Clone, Copy, Debug)]
pub struct Image {
    pub texture: Texture,
    pub swizzle: u32,
    /// The bytes of one element (a texel, or a compressed format's block).
    texel: u32,
    /// Where its DCC keys are, when it is read compressed; 0 when not. Only a render target
    /// the device holds is read so: its image has the texels, whatever the keys say.
    pub keys: u64,
}

impl Image {
    pub fn from_words(words: [u32; 8]) -> Result<Self, String> {
        let [low, second, size, third, rest @ ..] = words;
        let other = second & FIRST_BITS[0] | size & FIRST_BITS[1] | third & THIRD_BITS;
        let keys = match rest[2] & METADATA_COMPRESSED {
            0 => 0,
            _ => (u64::from(rest[2] >> 24) | u64::from(rest[3]) << 8) << 8,
        };
        let rest = [
            rest[0] & FOURTH_OTHERS,
            rest[1] & !(UNREAD | FIFTH_READ),
            rest[2] & !METADATA,
            0,
        ];
        let format = second >> 20 & 0x1ff;
        let known = FORMATS.iter().find(|known| known.0 == format);
        let found = known.and_then(|(_, pair)| Some((*pair, element(pair.0)?.0)));
        let Some(((data, number), texel)) = found.filter(|_| other == 0 && rest == [0; 4]) else {
            return Err(format!("a texture with the words {words:08x?}"));
        };
        let width = (second >> 30 | (size & 0xfff) << 2) + 1;
        let height = (size >> 14 & 0x3fff) + 1;
        let shape = shape(words, height)?;
        if third >> 28 == IMAGE_CUBE && width != height {
            return Err(format!(
                "a cube that is not square, with the words {words:08x?}"
            ));
        }
        let select = |index: u32| third >> (index * 3) & 7;
        let texture = Texture {
            address: (u64::from(low) | u64::from(second & 0xff) << 32) << 8,
            width,
            height,
            pitch: width,
            data_format: data,
            number_format: number,
            channels: [select(0), select(1), select(2), select(3)],
            base_level: shape.levels.0,
            last_level: shape.levels.1,
            levels: shape.held,
            least_level: 0,
            // The PS4's, which nothing reads for a texture over a target (`in_memory`).
            tile_mode: 0,
            padded: false,
            kind: shape.kind,
            depth: shape.depth,
            base_layer: shape.layers.0,
            last_layer: shape.layers.1,
            neo: false,
        };
        let swizzle = third >> 20 & 0x1f;
        Ok(Self {
            texture,
            swizzle,
            texel,
            keys,
        })
    }

    /// The bytes of one element (a texel, or a compressed format's block).
    pub fn element_bytes(&self) -> u32 {
        self.texel
    }

    /// The texture as the PS4's texture code reads it from memory: in a swizzle mode
    /// (`GFX10_SWIZZLES`, `tiling::Swizzle`), or in linear rows, which the PS4's general linear
    /// mode has when the pitch is this one. **A linear row is padded to 256 bytes.** Word 4,
    /// which could give another pitch, is 0 here. reference-matched, the same in both: rps5e
    /// `ps5gpu/src/tiling_layout.rs:143-168` (`linear_mips`), AnyPS5
    /// `TextureTiling.cpp:26-28,166-200` (`FillLinearMipLayout`).
    pub fn in_memory(&self) -> Result<Texture, String> {
        if self.keys != 0 {
            let (at, keys) = (self.texture.address, self.keys);
            return Err(format!(
                "a texture in memory at {at:#x} read through DCC keys at {keys:#x}"
            ));
        }
        if self.swizzle != LINEAR {
            let tile_mode = GFX10_SWIZZLES + self.swizzle;
            return Ok(Texture {
                tile_mode,
                ..self.texture
            });
        }
        // What a select of a channel that the format doesn't have reads wasn't looked into.
        let channels = self.texture.channels;
        if self.texel == 1 && channels.iter().any(|select| *select > 4) {
            return Err(format!(
                "a texture in memory at {:#x} of one channel, with the selects {channels:?}",
                self.texture.address
            ));
        }
        // Rows padded to 256 bytes, the levels smallest first, a slab for each slice or layer
        // holding the whole chain (`tiling/rows.rs`): swizzle mode 0 of the gfx10 modes.
        Ok(Texture {
            tile_mode: GFX10_SWIZZLES + GFX10_LINEAR,
            ..self.texture
        })
    }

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
                data == texture.data_format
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

pub fn sampler(words: [u32; 4]) -> Result<Sampler, String> {
    let mut others = words.iter().zip(SAMPLER_BITS);
    match others.any(|(word, bits)| word & !bits != 0) {
        true => Err(format!("a sampler with the words {words:08x?}")),
        false => Ok(Sampler::from_words(words)),
    }
}
