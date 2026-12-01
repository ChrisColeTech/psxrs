//! Display surfaces: what a VideoOut pixel-format word means for the bytes of a buffer.
//! reference-matched: shadPS4Plus `videoout/buffer.h:15-23` (the format words) and
//! `video_core/renderer_vulkan/vk_presenter.cpp` `ConvertPixelFormat` (A8R8G8B8 is B8G8R8A8 in
//! memory, A8B8G8R8 is R8G8B8A8; both sRGB-encoded).

use super::Error;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayFormat {
    /// Bytes B, G, R, A; sRGB-encoded.
    Bgra8Srgb,
    /// Bytes R, G, B, A; sRGB-encoded.
    Rgba8Srgb,
}

pub const FORMAT_A8R8G8B8_SRGB: u32 = 0x8000_0000;
pub const FORMAT_A8B8G8R8_SRGB: u32 = 0x8000_2200;

impl DisplayFormat {
    /// The format a VideoOut pixel-format word names; a word this GPU stack cannot show yet
    /// is an error that names it.
    pub fn from_word(word: u32) -> Result<Self, Error> {
        match word {
            FORMAT_A8R8G8B8_SRGB => Ok(Self::Bgra8Srgb),
            FORMAT_A8B8G8R8_SRGB => Ok(Self::Rgba8Srgb),
            other => Err(Error::Request(format!(
                "display pixel format {other:#010x} is not implemented"
            ))),
        }
    }

    pub const fn texel_bytes(self) -> u64 {
        4
    }

    /// One texel's bytes as R, G, B, A.
    pub fn rgba(self, texel: [u8; 4]) -> [u8; 4] {
        match self {
            Self::Bgra8Srgb => [texel[2], texel[1], texel[0], texel[3]],
            Self::Rgba8Srgb => texel,
        }
    }
}

/// Where a `source`-sized picture goes in a `target`-sized area, keeping its aspect ratio:
/// the largest centred rectangle (x, y, width, height).
pub fn fit(source: (u32, u32), target: (u32, u32)) -> (u32, u32, u32, u32) {
    let (sw, sh) = (u64::from(source.0.max(1)), u64::from(source.1.max(1)));
    let (tw, th) = (u64::from(target.0), u64::from(target.1));
    let (width, height) = if tw * sh <= th * sw {
        (tw, tw * sh / sw)
    } else {
        (th * sw / sh, th)
    };
    (
        ((tw - width) / 2) as u32,
        ((th - height) / 2) as u32,
        width as u32,
        height as u32,
    )
}

/// The height of a macro tile of a tiled display surface, in rows. reference-matched: AMD's
/// address library gives the 2D display tile mode 64-texel macro tiles on this GPU, and
/// Neptunia x SK's own targets for its 1920 x 1080 buffers are 1088 rows.
pub const TILED_ROWS: u64 = 64;

/// The one texel a buffer holds throughout, if it holds only one. Tiling arranges texels and
/// changes none, so a tiled surface of a single value is that value at every position, in any
/// tile mode: the one tiled picture that can be read without a detiler.
pub fn single_texel(bytes: &[u8]) -> Option<[u8; 4]> {
    let (texels, rest) = bytes.as_chunks::<4>();
    let first = *texels.first()?;
    (rest.is_empty() && texels.iter().all(|texel| *texel == first)).then_some(first)
}

/// A display surface's shape in memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SurfaceShape {
    pub format: DisplayFormat,
    pub width: u32,
    pub height: u32,
    /// Texels per row in memory.
    pub pitch: u32,
}

impl SurfaceShape {
    /// Checks the shape and returns the bytes its rows occupy.
    pub fn byte_count(&self) -> Result<u64, Error> {
        if self.width == 0 || self.height == 0 || self.pitch < self.width {
            return Err(Error::Request(format!(
                "display surface {} x {} with pitch {} is not a surface",
                self.width, self.height, self.pitch
            )));
        }
        Ok(u64::from(self.pitch) * u64::from(self.height) * self.format.texel_bytes())
    }

    /// The bytes the surface occupies when it is tiled: its rows rounded up to whole macro
    /// tiles, where any of its texels may lie.
    pub fn tiled_byte_count(&self) -> Result<u64, Error> {
        let rows = u64::from(self.height).next_multiple_of(TILED_ROWS);
        Ok(self.byte_count()? / u64::from(self.height) * rows)
    }

    /// The surface's rows without their padding, as R, G, B, A bytes.
    pub fn to_rgba(&self, bytes: &[u8]) -> Vec<u8> {
        self.texels(bytes, |rgba| rgba)
    }

    /// The surface's rows without their padding, as B, G, R, A bytes.
    pub fn to_bgra(&self, bytes: &[u8]) -> Vec<u8> {
        self.texels(bytes, |rgba| [rgba[2], rgba[1], rgba[0], rgba[3]])
    }

    fn texels(&self, bytes: &[u8], order: fn([u8; 4]) -> [u8; 4]) -> Vec<u8> {
        let (width, pitch) = (self.width as usize, self.pitch as usize);
        let mut out = Vec::with_capacity(width * self.height as usize * 4);
        for row in bytes.chunks(pitch * 4).take(self.height as usize) {
            for texel in row.as_chunks::<4>().0.iter().take(width) {
                let rgba = self.format.rgba(*texel);
                out.extend_from_slice(&order(rgba));
            }
        }
        out
    }
}
