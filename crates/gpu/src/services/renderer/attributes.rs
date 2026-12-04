//! Integer vertex attributes. The modules declare every input as four floats and use a float's
//! bits as the register's word, so an integer is given to the device as a 32-bit word of the
//! same bits, in a stream of its own: what the console's fetch leaves in the register.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:66-80` (4 is unsigned, 5 is
//! signed), `renderer_vulkan/liverpool_to_vk.cpp:562-727` (the integer formats). Channels a
//! format does not have are 0, 0 and 1, as Vulkan fills them.

use crate::model::descriptors::BufferView;

const UNSIGNED: u32 = 4;
const SIGNED: u32 = 5;
/// Four words for each element.
pub(super) const WORDS_STRIDE: u32 = 16;

/// An integer format: how many channels it has and the bytes of each.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Integers {
    channels: usize,
    size: usize,
    signed: bool,
}

/// The view's integer format, when it has one.
pub(super) fn integers(view: &BufferView) -> Option<Integers> {
    let signed = match view.number_format {
        UNSIGNED => false,
        SIGNED => true,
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
        signed,
    })
}

impl Integers {
    /// The element at `bytes` as four words; bytes past the end read as zero.
    fn element(self, bytes: &[u8]) -> [u32; 4] {
        let mut words = [0, 0, 0, 1];
        for (channel, word) in words.iter_mut().take(self.channels).enumerate() {
            let mut value = [0u8; 4];
            let start = channel * self.size;
            for (place, byte) in value.iter_mut().take(self.size).enumerate() {
                *byte = bytes.get(start + place).copied().unwrap_or(0);
            }
            let unused = 32 - self.size as u32 * 8;
            let raw = u32::from_le_bytes(value) << unused;
            *word = match self.signed {
                true => (raw.cast_signed() >> unused).cast_unsigned(),
                false => raw >> unused,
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
