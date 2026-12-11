//! UBNORM textures (number format 10). A channel's stored `u` reads as `(u - h) / (h - 1)`,
//! no less than -1, where `h` is half its range (2^(n-1)): exactly SNORM of `u` with its sign
//! bit flipped. The device has no UBNORM format, so such a texture is uploaded as SNORM with
//! each channel's top bit flipped; the bytes kept and compared stay the guest's.
//! reference-matched: shadPS4 `shader_recompiler/ir/reinterpret.h:49-54` (`ApplyUnormToUbnorm`:
//! `half = max / 2 + 1`, `(u - half) / (half - 1)`, max -1) and `video_core/amdgpu/
//! pixel_format.h:279-292` (8- and 16-bit channels).

use crate::model::descriptors::Texture;

/// `IMG_NUM_FORMAT_UBNORM`, and SNORM, the number format it is uploaded as.
const UBNORM: u32 = 10;
const SNORM: u32 = 1;

/// The texture's data format, the number format to make the device's format from, and the
/// channel bytes to flip: SNORM and a width for UBNORM of 8- or 16-bit channels, else as it is.
pub(crate) fn uploaded(texture: &Texture) -> (u32, u32, Option<u8>) {
    let (data, number) = (texture.data_format, texture.number_format);
    let (number, biased) = number_of(data, number);
    (data, number, biased)
}

fn number_of(data: u32, number: u32) -> (u32, Option<u8>) {
    let width = match data {
        1 | 3 | 10 => 1,
        2 | 5 | 12 => 2,
        _ => return (number, None),
    };
    match number {
        UBNORM => (SNORM, Some(width)),
        _ => (number, None),
    }
}

/// Flips the sign bit of every `width`-byte little-endian channel of `bytes`.
pub(crate) fn unbias(bytes: &mut [u8], width: u8) {
    for channel in bytes.chunks_exact_mut(usize::from(width.max(1))) {
        if let Some(top) = channel.last_mut() {
            *top ^= 0x80;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16_16 UBNORM is uploaded as SNORM with 2-byte channels; 32-bit or float ones are not.
    #[test]
    fn a_ubnorm_texture_of_narrow_channels_is_uploaded_as_snorm() {
        assert_eq!(number_of(5, UBNORM), (SNORM, Some(2)));
        assert_eq!(number_of(10, UBNORM), (SNORM, Some(1)));
        assert_eq!(number_of(5, 0), (0, None));
        assert_eq!(number_of(4, UBNORM), (UBNORM, None));
    }

    /// u = 0x8000 is 0, 0xffff is 1, 0 and 1 are -1: SNORM's 0, 0x7fff, 0x8000 and 0x8001.
    #[test]
    fn flipping_the_sign_bit_reads_ubnorm_as_snorm() {
        let mut bytes = [0x00, 0x80, 0xff, 0xff, 0x00, 0x00, 0x01, 0x00];
        unbias(&mut bytes, 2);
        assert_eq!(bytes, [0x00, 0x00, 0xff, 0x7f, 0x00, 0x80, 0x01, 0x80]);
        let mut eight = [0x80, 0xff];
        unbias(&mut eight, 1);
        assert_eq!(eight, [0x00, 0x7f]);
    }
}
