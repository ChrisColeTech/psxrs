//! DCC keys of 0x10 ("single", AnyPS5 `DccKeys::ClearSingle`): every 256-byte block of the
//! surface is its first texel, whatever the block's other texels hold. A fast clear to a colour
//! that no clear code names writes the colour into the first texel of each block and the code
//! into the keys (GTA VI's `94382e5b` fills the keys of its scene targets with it). The target
//! reads as that colour when every block's first texel is the same one; blocks that differ are
//! refused by name.
//!
//! reference-matched: AnyPS5 `DccMetadata.cpp:57` (`0x10` is `ClearSingle`), `:63-69`
//! (`ExpandSingleBlocks`), `:849-855` (`ReadTextureSurface`), `:857` (`SingleKeysReadable`).

use os::GuestAccess;

use super::dcc_start::{colour, colour_16_16, colour_32_32};
use super::refuse;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Target};

/// The key byte of a "single" fast clear.
pub(super) const SINGLE: u8 = 0x10;
/// The bytes of surface one key covers.
const KEY_BLOCK: usize = 256;
const FORMAT_16_16: u32 = 5;
const FORMAT_32_32: u32 = 11;

/// The one colour that the first texel of every key block of `target`'s drawn level holds.
pub(super) fn colour_of(target: &Target, memory: &dyn GuestAccess) -> Result<[f32; 4], Error> {
    let at = target.address;
    let Format::Color { data, order, .. } = target.layout.format else {
        return refuse(format!("single DCC keys on the depth surface at {at:#x}"));
    };
    let width = target.layout.format.texel_bytes() as usize;
    let (address, bytes) = target.level_texels();
    let mut texels = vec![0; bytes as usize];
    memory.read(address, &mut texels)?;
    let first = |block: &[u8]| block.get(..width).map(<[u8]>::to_vec);
    let mut blocks = texels.chunks(KEY_BLOCK).map(first);
    let Some(Some(one)) = blocks.next() else {
        return refuse(format!("single DCC keys on the empty surface at {at:#x}"));
    };
    if let Some(index) = blocks.position(|block| block.as_ref() != Some(&one)) {
        return refuse(format!(
            "the target at {at:#x} has single DCC keys, and its blocks start with {one:02x?} \
             (block 0) and, in block {}, {:02x?}",
            index + 1,
            first(&texels[(index + 1) * KEY_BLOCK..]).unwrap_or_default()
        ));
    }
    let word = |at: usize| u32::from_le_bytes([one[at], one[at + 1], one[at + 2], one[at + 3]]);
    let known = match (data, width) {
        (FORMAT_32_32, 8) => colour_32_32(0x20, [word(0), word(4)]),
        (FORMAT_16_16, 4) => colour_16_16(0x20, word(0).to_le_bytes()),
        (_, 4) => colour(0x20, word(0).to_le_bytes(), order),
        _ => None,
    };
    known.ok_or_else(|| {
        Error::Unsupported(format!(
            "the target at {at:#x} has single DCC keys, and its texels are of data format \
             {data}, {width} bytes, which has no decoding of a first texel"
        ))
    })
}

#[cfg(test)]
#[path = "tests/dcc_single.rs"]
mod tests;
