//! The resource descriptors a draw's user data and tables hold, and the depth target's
//! registers, read out as plain values. Pure decoding.
//! reference-matched: shadPS4Plus `video_core/amdgpu/resource.h:15-36` (V#: a 44-bit byte
//! address, the stride in bits 48-61, the record count, then the channel selects in bits 0-11
//! of word 3, the number format in 12-14 and the data format in 15-18), `:141-170` (T#: the
//! address in units of 256 bytes over 38 bits, the data format in bits 20-25 of word 1 and the
//! number format in 26-29, width and height minus one in word 2, the channel selects, mip
//! levels, tiling index in bits 20-24, power-of-two padding in bit 25 and type in 28-31 of word
//! 3, the depth minus one in bits 0-12 and the pitch minus one in bits 13-26 of word 4, the
//! first and last layer in word 5), `:418-496` (S#: three clamp modes and the anisotropy ratio
//! in bits 9-11 of word 0, the least and greatest level in bits 0-11 and 12-23 of word 1, the
//! level bias in bits 0-13 and the filters of word 2),
//! `regs_depth.h:186-250` (the depth target).

use super::Registers;
use crate::constants::registers::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BufferView {
    pub address: u64,
    pub stride: u32,
    pub records: u32,
    pub data_format: u32,
    pub number_format: u32,
}

impl BufferView {
    pub fn from_words(words: [u32; 4]) -> Self {
        Self {
            address: u64::from(words[0]) | u64::from(words[1] & 0xfff) << 32,
            stride: words[1] >> 16 & 0x3fff,
            records: words[2],
            number_format: words[3] >> 12 & 7,
            data_format: words[3] >> 15 & 0xf,
        }
    }

    /// The bytes the view covers: records of `stride` bytes, or `records` bytes without one.
    pub fn bytes(&self) -> u64 {
        u64::from(self.stride.max(1)) * u64::from(self.records)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Texture {
    pub address: u64,
    pub width: u32,
    pub height: u32,
    /// Texels per row in memory.
    pub pitch: u32,
    pub data_format: u32,
    pub number_format: u32,
    /// What each output channel reads: 0 zero, 1 one, 4 red, 5 green, 6 blue, 7 alpha.
    pub channels: [u32; 4],
    /// The levels the descriptor shows.
    pub base_level: u32,
    pub last_level: u32,
    /// The levels its surface holds: on the PS4 to the last one shown, on the PS5 to
    /// `MAX_MIP` (word 5), which may be past it.
    pub levels: u32,
    /// The least level a sample may read, in units of 1/256.
    pub least_level: u32,
    pub tile_mode: u32,
    /// Every level's size in memory, and the slice count, is rounded up to a power of two.
    pub padded: bool,
    /// 9 is a 2D image, 10 a volume, 11 a cube, 13 a 2D array.
    pub kind: u32,
    /// A volume's slices, an array's layers, or a cube's count of six faces.
    pub depth: u32,
    /// The layers (a cube's faces) the descriptor shows.
    pub base_layer: u32,
    pub last_layer: u32,
    /// A PS4 Pro tile layout or compressed colour (word 6 bits 21 and 24): not read.
    pub neo: bool,
}

impl Texture {
    pub fn from_words(words: [u32; 8]) -> Self {
        let select = |index: u32| words[3] >> (index * 3) & 7;
        Self {
            address: (u64::from(words[0]) | u64::from(words[1] & 0x3f) << 32) << 8,
            data_format: words[1] >> 20 & 0x3f,
            number_format: words[1] >> 26 & 0xf,
            width: (words[2] & 0x3fff) + 1,
            height: (words[2] >> 14 & 0x3fff) + 1,
            channels: [select(0), select(1), select(2), select(3)],
            base_level: words[3] >> 12 & 0xf,
            last_level: words[3] >> 16 & 0xf,
            levels: (words[3] >> 16 & 0xf) + 1,
            least_level: words[1] >> 8 & 0xfff,
            tile_mode: words[3] >> 20 & 0x1f,
            padded: words[3] & 1 << 25 != 0,
            kind: words[3] >> 28,
            depth: (words[4] & 0x1fff) + 1,
            pitch: (words[4] >> 13 & 0x3fff) + 1,
            base_layer: words[5] & 0x1fff,
            last_layer: words[5] >> 13 & 0x1fff,
            neo: words[6] & (1 << 21 | 1 << 24) != 0,
        }
    }

    /// The part of a `target`-sized render target this texture shows, when it is smaller than
    /// the target: texture coordinates span the texture's own width and height, and a target
    /// is padded to whole tiles (a 1920 x 1080 view of a 1920 x 1088 target).
    pub fn part_of(&self, target: (u32, u32)) -> Option<(u32, u32)> {
        let part = (self.width.min(target.0), self.height.min(target.1));
        (part != target).then_some(part)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sampler {
    /// Per axis: 0 wrap, 1 mirror, 2 clamp to the last texel, others border and mirror-once.
    pub clamp: [u32; 3],
    /// The anisotropic filters' ratio as a power of two: 4 is 16 to one, the greatest.
    pub ratio: u32,
    /// 0 point, 1 bilinear, 2 and 3 their anisotropic forms.
    pub magnify: u32,
    pub minify: u32,
    /// 0 none, 1 point, 2 linear.
    pub mip: u32,
    /// The least and greatest level, and what is added to one, in units of 1/256.
    pub levels: [u32; 2],
    pub bias: i32,
    /// The border clamp modes' colour (word 3 bits 30-31): 0 transparent black, 1 opaque
    /// black, 2 opaque white, 3 one from a table of the game's.
    pub border: u32,
}

impl Sampler {
    pub fn from_words(words: [u32; 4]) -> Self {
        Self {
            clamp: [words[0] & 7, words[0] >> 3 & 7, words[0] >> 6 & 7],
            ratio: words[0] >> 9 & 7,
            magnify: words[2] >> 20 & 3,
            minify: words[2] >> 22 & 3,
            mip: words[2] >> 26 & 3,
            levels: [words[1] & 0xfff, words[1] >> 12 & 0xfff],
            // A signed number of 14 bits.
            bias: (words[2] << 18).cast_signed() >> 18,
            border: words[3] >> 30,
        }
    }
}

/// The depth target the registers name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthTarget {
    pub address: u64,
    pub pitch: u32,
    pub height: u32,
    /// 1 is 16-bit, 3 is 32-bit float.
    pub format: u32,
    /// The value this draw clears depth to first, when it does.
    pub clear: Option<f32>,
    /// The target has a stencil plane, at this address (`DB_STENCIL_WRITE_BASE`, the plane the
    /// draw writes) when the register names one.
    pub stencil: bool,
    pub stencil_plane: Option<u64>,
    /// The value this draw clears the stencil plane to first, when it does.
    pub stencil_clear: Option<u32>,
}

/// The depth target, or `None` when no depth format or address is set.
pub fn depth_target(registers: &Registers) -> Option<DepthTarget> {
    let format = registers.get(DEPTH_INFO) & 3;
    let address = u64::from(registers.get(DEPTH_WRITE_BASE)) << 8;
    if format == 0 || address == 0 {
        return None;
    }
    let size = registers.get(DEPTH_SIZE);
    let control = registers.get(DEPTH_RENDER_CONTROL);
    let (clears, clears_stencil) = (control & 1 != 0, control & 2 != 0);
    let stencil = registers.get(STENCIL_INFO) & 1 != 0;
    let plane = u64::from(registers.get(STENCIL_WRITE_BASE)) << 8;
    Some(DepthTarget {
        stencil,
        stencil_plane: (stencil && plane != 0).then_some(plane),
        stencil_clear: clears_stencil.then(|| registers.get(STENCIL_CLEAR) & 0xff),
        address,
        pitch: ((size & 0x7ff) + 1) * 8,
        height: ((size >> 11 & 0x7ff) + 1) * 8,
        format,
        clear: clears.then(|| f32::from_bits(registers.get(DEPTH_CLEAR))),
    })
}
