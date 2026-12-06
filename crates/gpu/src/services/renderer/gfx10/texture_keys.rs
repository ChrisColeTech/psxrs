//! A T# read through DCC keys whose memory is not a target the device holds. When every key
//! says its block is uncompressed (0xff), the texels are in memory as they are, and the
//! texture is read from there like any other. Any other key needs the blocks decompressed,
//! which is refused by name with the codes found.
//!
//! reference-matched: rps5e `ps5gpu/src/dcc.rs:21` (a decompressed surface's keys are 0xff);
//! the keys' size, `Layout::htile_bytes` (rps5e `render/mod.rs:522-534`, four-byte texels).

use std::collections::BTreeMap;

use os::GuestAccess;

use crate::model::Error;
use crate::model::gfx10::descriptors::Image;
use crate::model::gfx10::surfaces::{Format, Layout, UNCOMPRESSED_KEY};

/// The T# to read from memory: `image` without its keys when they all say uncompressed.
pub(super) fn uncompressed(image: &Image, memory: &dyn GuestAccess) -> Result<Image, Error> {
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
    };
    let size = usize::try_from(layout.htile_bytes()).map_err(|_| refuse("their size".into()))?;
    let mut found = vec![0; size];
    memory.read(keys, &mut found)?;
    let mut codes = BTreeMap::new();
    for key in found {
        *codes.entry(key).or_insert(0u64) += 1;
    }
    if codes.keys().all(|code| *code == UNCOMPRESSED_KEY) {
        let mut plain = *image;
        plain.keys = 0;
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
