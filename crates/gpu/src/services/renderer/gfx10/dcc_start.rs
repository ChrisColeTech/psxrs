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

use super::reader::Reader;
use super::refuse;
use super::{colors, depth_start};
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Rendered, Target, UNCOMPRESSED_KEY as UNCOMPRESSED};

/// `CB_COLOR0_CLEAR_WORD0`; another slot's is in its block of colour registers.
const CLEAR_WORD: usize = 0x323;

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
    let Format::Color { order, .. } = target.layout.format else {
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
    colour(code, texel, order).map(Some).ok_or_else(|| {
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

#[cfg(test)]
#[path = "tests/dcc_start.rs"]
mod tests;
