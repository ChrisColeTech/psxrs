//! A T# read through DCC keys whose memory is not a target the device holds. When every key
//! says its block is uncompressed (0xff), the texels are in memory as they are, and the
//! texture is read from there like any other. When every key is the clear code 0x00 (transparent
//! black) on a one-level, one-layer surface, it is decompressed in place: its texels become
//! zeros and its keys 0xff, then it is read as memory (every level of a chain: GTA VI's
//! `0xfbc97e0000`, o18). A mix of the two (GTA VI's `0xfbc97e0000` again, keys 0x00 and 0xff)
//! is decompressed in place too: the 256 bytes of each 0x00 key become zeros. Any other key
//! needs its blocks decompressed, which is refused by name with the codes found.
//!
//! reference-matched: rps5e `ps5gpu/src/dcc.rs:7-31` (a surface whose keys are all one clear
//! code reads as its colour; its keys then become 0xff), `render/formats.rs:519-532` (0x00 is
//! transparent black);
//! the keys' size, `Layout::htile_bytes` (rps5e `render/mod.rs:522-534`, four-byte texels;
//! every level's, `surfaces/levels.rs`).

use std::collections::BTreeMap;

use os::GuestAccess;

use crate::model::Error;
use crate::model::gfx10::descriptors::Image;
use crate::model::gfx10::surfaces::{CLEAR_ZERO_KEY, Format, Layout, UNCOMPRESSED_KEY};

/// The bytes of surface one DCC key covers (AnyPS5 `DccMetadata.cpp` `KeyBytes`).
const KEY_BLOCK: u64 = 256;

/// The T# to read from memory: `image` without its keys when they all say uncompressed.
/// A dispatch's T# in memory takes its keys so too (`dispatch_targets.rs`).
pub(in super::super::super) fn uncompressed(
    image: &Image,
    memory: &dyn GuestAccess,
) -> Result<Image, Error> {
    if image.keys == 0 {
        return Ok(*image);
    }
    let (at, keys, texture) = (image.texture.address, image.keys, &image.texture);
    let refuse = |what: String| {
        Error::Unsupported(format!(
            "a texture in memory at {at:#x} read through DCC keys at {keys:#x}: {what}"
        ))
    };
    if image.element_bytes() != 4 {
        return Err(refuse(format!("{}-byte texels", image.element_bytes())));
    }
    let layout = Layout {
        width: texture.width,
        height: texture.height,
        swizzle: image.swizzle,
        format: Format::Color {
            data: texture.data_format,
            number: texture.number_format,
            order: 0,
        },
        htile: keys,
        stencil: 0,
        levels: texture.levels.max(1),
        level: 0,
    };
    let size = usize::try_from(layout.htile_bytes()).map_err(|_| refuse("their size".into()))?;
    let mut found = vec![0; size];
    memory.read(keys, &mut found)?;
    let mut codes = BTreeMap::new();
    for key in &found {
        *codes.entry(*key).or_insert(0u64) += 1;
    }
    let mut plain = *image;
    plain.keys = 0;
    if codes.keys().all(|code| *code == UNCOMPRESSED_KEY) {
        return Ok(plain);
    }
    // One layer; every level of it (the keys and the plane both cover the whole chain, o18).
    let one_layer = texture.depth <= 1;
    if one_layer && codes.keys().all(|code| *code == CLEAR_ZERO_KEY) {
        // Every block is the clear to transparent black: decompressed in place, its texels
        // are zeros and its keys say uncompressed (rps5e's consume pass).
        let whole = Some(layout.color_bytes()).filter(|it| *it != u64::MAX);
        let whole = whole.ok_or_else(|| refuse("a chain of levels it can't lay out".into()))?;
        let bytes = usize::try_from(whole).map_err(|_| refuse("size".into()))?;
        memory.write(at, &vec![0; bytes])?;
        memory.write(keys, &vec![UNCOMPRESSED_KEY; size])?;
        return Ok(plain);
    }
    let known = |code: &u8| *code == CLEAR_ZERO_KEY || *code == UNCOMPRESSED_KEY;
    if one_layer && codes.keys().all(known) {
        // Some blocks are the clear to transparent black and the rest are in memory: the
        // cleared blocks (256 bytes a key) become zeros, then every key says uncompressed.
        let whole = layout.color_bytes();
        let whole = Some(whole).filter(|it| *it != u64::MAX);
        let whole = whole.ok_or_else(|| refuse("a chain of levels it can't lay out".into()))?;
        let mut start = 0;
        while let Some(first) = found[start..].iter().position(|k| *k == CLEAR_ZERO_KEY) {
            let first = start + first;
            let run = found[first..].iter().take_while(|k| **k == CLEAR_ZERO_KEY);
            start = first + run.count();
            let (from, to) = (
                (first as u64 * KEY_BLOCK).min(whole),
                start as u64 * KEY_BLOCK,
            );
            let zeros = vec![0; (to.min(whole) - from) as usize];
            memory.write(at + from, &zeros)?;
        }
        memory.write(keys, &vec![UNCOMPRESSED_KEY; size])?;
        return Ok(plain);
    }
    let codes: Vec<String> = codes
        .iter()
        .map(|(code, count)| format!("{code:#04x} x {count}"))
        .collect();
    Err(refuse(format!("keys {}", codes.join(", "))))
}

#[cfg(test)]
#[path = "tests/texture_keys.rs"]
mod tests;
