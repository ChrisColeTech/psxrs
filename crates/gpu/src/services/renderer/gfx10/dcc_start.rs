//! What a new colour target with DCC keys holds before its first draw. A fast clear writes no
//! texels: it fills the keys with one clear code, and the target then reads as that code's
//! colour. So a draw that uses what a new target held (blending into it) starts it with that
//! colour when every key byte holds one clear code. Any other keys are refused by name: 0xff
//! (uncompressed) means the texels are in memory, which is not read into a new target.
//!
//! reference-matched: rps5e `ps5gpu/src/dcc.rs` (the clear codes 0x00, 0x20, 0x40, 0x80,
//! 0xc0) and `render/formats.rs` `decode_dcc_clear`: 0x00 transparent black, 0x20 the
//! register clear colour (`CB_COLOR0_CLEAR_WORD0/1`, the stored texel), 0x40, 0x80 and 0xc0
//! the fixed clears (bit 7 the colour channels, bit 6 alpha, which is the last channel in the
//! two component orders built here).

use os::GuestAccess;

use super::dcc_single::{self as single, SINGLE};
use super::reader::Reader;
use super::refuse;
use super::{colors, depth_start};
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Rendered, Target, UNCOMPRESSED_KEY as UNCOMPRESSED};

/// `CB_COLOR0_CLEAR_WORD0`; another slot's is in its block of colour registers.
const CLEAR_WORD: usize = 0x323;
/// The data format 16_16 (`color.rs`).
const FORMAT_16_16: u32 = 5;
const FORMAT_32_32: u32 = 11;

/// What new targets that a draw reads start with: each colour target's colour, by its address,
/// and the depth surface's depth and stencil (`depth_start.rs`).
#[derive(Default)]
pub(super) struct Starts {
    pub color: Vec<(u64, [f32; 4])>,
    pub depth: Option<(f32, u32)>,
}

/// A target the draw draws into, whether the draw uses what it held, and its colour slot
/// (`None` for depth).
pub(super) type Drawn = (Target, bool, Option<usize>);

/// Checks that the targets may be drawn into; with each is whether the draw uses what it held.
/// Nothing is known about that for a new target, as its memory isn't read, unless its DCC keys
/// (or a depth surface's HTILE and stencil plane) say: answers what each new target starts
/// with, if the draw uses it.
pub(super) fn check(
    targets: &[Drawn],
    rendered: &Rendered,
    reader: Reader<'_>,
    memory: &dyn GuestAccess,
) -> Result<Starts, Error> {
    let mut together = Rendered::default();
    let mut start = Starts::default();
    for (target, uses_contents, slot) in targets {
        together.check(target).map_err(Error::Unsupported)?;
        together.add(*target);
        let new = rendered.check(target).map_err(Error::Unsupported)?;
        if new && *uses_contents {
            if matches!(target.layout.format, Format::Depth(_)) {
                start.depth = Some(depth_start::start(reader, target, rendered, memory)?);
                continue;
            }
            let slot = slot.unwrap_or(0);
            let Some(colour) = self::start(reader, target, slot, memory)? else {
                return refuse(format!(
                    "a draw that uses what the target at {:#x} held, and nothing was drawn there",
                    target.address
                ));
            };
            start.color.push((target.address, colour));
        }
    }
    Ok(start)
}

/// The colour (red, green, blue, alpha) `target`'s drawn level holds before its first draw,
/// from its keys; `None` for a target without keys, and for depth.
fn start(
    reader: Reader<'_>,
    target: &Target,
    slot: usize,
    memory: &dyn GuestAccess,
) -> Result<Option<[f32; 4]>, Error> {
    let Format::Color { order, data, .. } = target.layout.format else {
        return Ok(None);
    };
    // The drawn level's keys: the others say what the other levels hold.
    let Some((address, bytes)) = target.level_metadata(target.layout.level) else {
        return Ok(None);
    };
    let mut keys = vec![0; bytes as usize];
    memory
        .read(address, &mut keys)
        .map_err(|error| Error::Unsupported(error.to_string()))?;
    let code = keys[0];
    if keys.iter().any(|key| *key != code) {
        return refuse(format!(
            "a draw that uses what the target at {:#x} held: its DCC keys at {address:#x} are \
             not one clear code",
            target.address
        ));
    }
    let texel = reader
        .get(colors::register(CLEAR_WORD, slot))?
        .to_le_bytes();
    // A 32_32 float target's clear texel is two words (red, green).
    let second = match data {
        FORMAT_32_32 => reader.get(colors::register(CLEAR_WORD + 1, slot))?,
        _ => 0,
    };
    let known = match data {
        _ if code == SINGLE => Some(single::colour_of(target, memory)?),
        FORMAT_16_16 => colour_16_16(code, texel),
        FORMAT_32_32 => colour_32_32(code, [u32::from_le_bytes(texel), second]),
        _ => colour(code, texel, order),
    };
    known.map(Some).ok_or_else(|| {
        Error::Unsupported(format!(
            "a draw that uses what the target at {:#x} held: its DCC keys at {address:#x} all \
             hold {code:#x}{}",
            target.address,
            match code {
                UNCOMPRESSED => " (uncompressed: its texels are in memory)",
                _ => ", not a clear code",
            }
        ))
    })
}

/// The colour of clear `code` in an 8_8_8_8 target of component `order` (0: red first, 1: blue
/// first), whose register clear texel is `texel`.
pub(super) fn colour(code: u8, texel: [u8; 4], order: u32) -> Option<[f32; 4]> {
    let unit = |byte: u8| f32::from(byte) / 255.0;
    match code {
        0x00 => Some([0.0; 4]),
        0x20 => {
            let [first, second, third, alpha] = texel.map(unit);
            match order {
                0 => Some([first, second, third, alpha]),
                _ => Some([third, second, first, alpha]),
            }
        }
        0x40 | 0x80 | 0xc0 => {
            let rgb = f32::from(u8::from(code & 0x80 != 0));
            let alpha = f32::from(u8::from(code & 0x40 != 0));
            Some([rgb, rgb, rgb, alpha])
        }
        _ => None,
    }
}

/// The colour of clear `code` in a 16_16 float target: the register clear texel holds red in
/// its low half and green in its high half; blue is 0 and alpha 1 (the target has neither). The
/// fixed codes are 0 and 1, whatever the format.
pub(super) fn colour_16_16(code: u8, texel: [u8; 4]) -> Option<[f32; 4]> {
    if code != 0x20 {
        return colour(code, texel, 0);
    }
    let half = |low, high| half_to_float(u16::from_le_bytes([low, high]));
    Some([half(texel[0], texel[1]), half(texel[2], texel[3]), 0.0, 1.0])
}

/// The colour of clear `code` in a 32_32 float target: the register clear texel's two words are
/// red and green; blue is 0 and alpha 1. The fixed codes are 0 and 1.
pub(super) fn colour_32_32(code: u8, words: [u32; 2]) -> Option<[f32; 4]> {
    match code {
        0x20 => Some([f32::from_bits(words[0]), f32::from_bits(words[1]), 0.0, 1.0]),
        _ => colour(code, [0; 4], 0),
    }
}

/// An IEEE half as a float.
fn half_to_float(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (exponent, fraction) = (i32::from(bits >> 10 & 0x1f), f32::from(bits & 0x3ff));
    match exponent {
        0 => sign * fraction * 2f32.powi(-24),
        0x1f if fraction == 0.0 => sign * f32::INFINITY,
        0x1f => f32::NAN,
        _ => sign * (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    }
}

#[cfg(test)]
#[path = "tests/dcc_start.rs"]
mod tests;
