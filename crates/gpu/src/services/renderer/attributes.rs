//! Integer vertex attributes. The modules declare every input as four floats and use a float's
//! bits as the register's word, so an integer is given to the device as a 32-bit word of the
//! same bits, in a stream of its own: what the console's fetch leaves in the register.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:66-80` (4 is unsigned, 5 is
//! signed), `renderer_vulkan/liverpool_to_vk.cpp:562-727` (the integer formats). Channels a
//! format does not have are 0, 0 and 1, as Vulkan fills them.
//!
//! The 8- and 16-bit SnormNz attributes (number format 6), which no device format reads, take
//! the same stream: each channel's signed value `s` becomes the float `(2s + 1) / (2^n - 1)`,
//! never 0, and a missing channel is 0, 0 and 1.0. reference-matched: shadPS4
//! `video_core/amdgpu/pixel_format.h:296-308` (SnormNz is read as signed integers),
//! `shader_recompiler/ir/reinterpret.h:75-86` (`Sint8ToSnormNz`, `Sint16ToSnormNz`).

use crate::model::descriptors::BufferView;

const UNSIGNED: u32 = 4;
const SIGNED: u32 = 5;
const SNORM_NZ: u32 = 6;
/// Four words for each element.
pub(super) const WORDS_STRIDE: u32 = 16;

/// What each channel's bits become.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Number {
    Unsigned,
    Signed,
    /// The float bits of `(2s + 1) / (2^n - 1)`.
    SnormNz,
}

/// An integer format: how many channels it has and the bytes of each.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Integers {
    channels: usize,
    size: usize,
    number: Number,
}

/// The view's integer format, when it has one.
pub(super) fn integers(view: &BufferView) -> Option<Integers> {
    let number = match view.number_format {
        UNSIGNED => Number::Unsigned,
        SIGNED => Number::Signed,
        SNORM_NZ if [1, 2, 3, 5, 10, 12].contains(&view.data_format) => Number::SnormNz,
        _ => return None,
    };
    let (channels, size) = match view.data_format {
        1 => (1, 1),
        2 => (1, 2),
        3 => (2, 1),
        4 => (1, 4),
        5 => (2, 2),
        10 => (4, 1),
        11 => (2, 4),
        12 => (4, 2),
        13 => (3, 4),
        14 => (4, 4),
        _ => return None,
    };
    Some(Integers {
        channels,
        size,
        number,
    })
}

impl Integers {
    /// The element at `bytes` as four words; bytes past the end read as zero.
    fn element(self, bytes: &[u8]) -> [u32; 4] {
        let one = match self.number {
            Number::SnormNz => 1.0f32.to_bits(),
            _ => 1,
        };
        let mut words = [0, 0, 0, one];
        for (channel, word) in words.iter_mut().take(self.channels).enumerate() {
            let mut value = [0u8; 4];
            let start = channel * self.size;
            for (place, byte) in value.iter_mut().take(self.size).enumerate() {
                *byte = bytes.get(start + place).copied().unwrap_or(0);
            }
            let unused = 32 - self.size as u32 * 8;
            let raw = u32::from_le_bytes(value) << unused;
            let signed = raw.cast_signed() >> unused;
            *word = match self.number {
                Number::Unsigned => raw >> unused,
                Number::Signed => signed.cast_unsigned(),
                Number::SnormNz => {
                    let most = ((1u64 << (self.size * 8)) - 1) as f64;
                    ((2.0 * f64::from(signed) + 1.0) / most) as f32
                }
                .to_bits(),
            };
        }
        words
    }

    /// Every element of a stream, at `offset` in each `stride` bytes, as four words.
    pub(super) fn words(self, bytes: &[u8], stride: u32, offset: u32) -> Vec<u8> {
        let records = match stride {
            // Every vertex reads the one element there is.
            0 => 1,
            stride => bytes.len().div_ceil(stride as usize),
        };
        let starts = (0..records).map(|record| record * stride as usize + offset as usize);
        starts
            .flat_map(|start| self.element(bytes.get(start..).unwrap_or(&[])))
            .flat_map(u32::to_le_bytes)
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/attributes.rs"]
mod tests;
