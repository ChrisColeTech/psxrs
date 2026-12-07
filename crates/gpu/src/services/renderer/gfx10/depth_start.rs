//! What a new depth and stencil surface holds before its first draw, when that draw reads it
//! (a stencil test, a depth test) and no draw of ours cleared it. The DB reads depth through
//! HTILE: a tile whose word says it is cleared reads as that word's depth, whatever the plane
//! holds. A stencil plane kept out of HTILE (`DB_STENCIL_INFO` bit 29) is read as its bytes.
//! So the surface starts with one depth and one stencil value when every HTILE word is one
//! cleared word for the register clear depth, and every stencil byte is the same. Anything
//! else is refused by name: words that are not cleared say the depth is in the plane, which
//! is not read into a new surface, and a plane of mixed bytes is not either.
//!
//! reference-matched: AnyPS5 `Graphics/src/DepthSurface.cpp:356-366` (`htileProvesClear`,
//! depth-only HTILE: 0 is a tile cleared to 0.0, `0xfffffff0` one cleared to 1.0, and the
//! register clear depth must be that value) and `:620-647` (the stencil plane must hold one
//! value, every HTILE word must prove the clear, before a surface is taken as cleared).

use os::GuestAccess;

use super::depth_surface::HTILE;
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::{DEPTH_CLEAR, STENCIL_INFO};
use crate::model::Error;
use crate::model::gfx10::surfaces::{Rendered, Target};

/// A depth-only HTILE word of a tile cleared to 0.0, and of one cleared to 1.0.
pub(super) const CLEARED_TO_ZERO: u32 = 0;
pub(super) const CLEARED_TO_ONE: u32 = 0xffff_fff0;

/// The depth and stencil the new surface `target` holds, read from its HTILE and stencil
/// plane; refused by name when they don't each hold one value.
pub(super) fn start(
    reader: Reader<'_>,
    target: &Target,
    rendered: &Rendered,
    memory: &dyn GuestAccess,
) -> Result<(f32, u32), Error> {
    let what = format!(
        "a draw that uses what the depth surface at {:#x} held, and nothing was drawn there",
        target.address
    );
    let Some((htile, bytes)) = target.htile() else {
        return super::depth_plane::start(&what, target, rendered, memory);
    };
    let stencil_info = reader.get(STENCIL_INFO)?;
    if stencil_info & HTILE == 0 {
        return refuse(format!(
            "{what}: it keeps stencil in its HTILE at {htile:#x} (context register \
             {STENCIL_INFO:#x} is {stencil_info:#x})"
        ));
    }
    let (stencil, plane) = target.stencil_plane().unwrap_or_default();
    for (address, size) in [(htile, bytes), (stencil, plane)] {
        if let Err(reason) = rendered.check_memory(address, size) {
            return refuse(format!("{what}: {reason}"));
        }
    }
    let held = read(memory, htile, bytes).map_err(|error| unread(&what, error))?;
    let words: Vec<u32> = held
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_le_bytes)
        .collect();
    let first = words.first().copied().unwrap_or(u32::MAX);
    if let Some(at) = words.iter().position(|word| *word != first) {
        return refuse(format!(
            "{what}: its HTILE words are not one value (at {htile:#x}, {first:#x}; at {:#x}, \
             {:#x})",
            htile + 4 * at as u64,
            words[at]
        ));
    }
    let clear = reader.float(DEPTH_CLEAR)?;
    let depth = match first {
        CLEARED_TO_ZERO => 0.0,
        CLEARED_TO_ONE => 1.0,
        _ => {
            return refuse(format!(
                "{what}: every HTILE word at {htile:#x} is {first:#x}, not a cleared tile"
            ));
        }
    };
    if depth != clear {
        return refuse(format!(
            "{what}: its HTILE at {htile:#x} says cleared to {depth}, and the clear depth \
             (context register {DEPTH_CLEAR:#x}) is {clear}"
        ));
    }
    Ok((depth, stencil_value(&what, (stencil, plane), memory)?))
}

/// The one value the stencil plane `(address, bytes)` holds; 0 without a plane. A surface
/// without a stencil plane has nothing more to start with.
pub(super) fn stencil_value(
    what: &str,
    (stencil, plane): (u64, u64),
    memory: &dyn GuestAccess,
) -> Result<u32, Error> {
    let texels = match stencil {
        0 => Vec::new(),
        _ => read(memory, stencil, plane).map_err(|error| unread(what, error))?,
    };
    let value = texels.first().copied().unwrap_or(0);
    if let Some(at) = texels.iter().position(|texel| *texel != value) {
        return refuse(format!(
            "{what}: its stencil plane at {stencil:#x} holds {value:#x} and, at {:#x}, {:#x}",
            stencil + at as u64,
            texels[at]
        ));
    }
    Ok(u32::from(value))
}

pub(super) fn read(memory: &dyn GuestAccess, address: u64, bytes: u64) -> Result<Vec<u8>, String> {
    let mut held = vec![0; bytes as usize];
    let read = memory.read(address, &mut held);
    read.map(|()| held).map_err(|error| error.to_string())
}

pub(super) fn unread(what: &str, reason: String) -> Error {
    Error::Unsupported(format!("{what}, which can't be read: {reason}"))
}
