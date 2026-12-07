//! What a new depth surface without HTILE holds before its first draw, when that draw reads it.
//! With no HTILE the DB reads the depth plane's own texels, so the surface starts with one depth
//! when every texel of the plane is the same value (a fill the title did by the CPU or a
//! dispatch), and one stencil value when the stencil plane is one byte. Anything else is refused
//! by name, as is a depth format other than Z_32_FLOAT and Z_16.
//!
//! reference-matched: AnyPS5 `Graphics/src/DepthSurface.cpp:470-490` (a plane without HTILE
//! must hold one depth word in [0, 1] and one stencil byte) and `:3836-3860` (`uniformWord`,
//! `uniformByte`).

use os::GuestAccess;

use super::depth_start::{read, stencil_value, unread};
use super::refuse;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Rendered, Target};

/// The depth and stencil the new surface `target` holds in its planes' memory.
pub(super) fn start(
    what: &str,
    target: &Target,
    rendered: &Rendered,
    memory: &dyn GuestAccess,
) -> Result<(f32, u32), Error> {
    let what = format!("{what}, and it has no HTILE");
    let (depth, bytes) = target.level_texels();
    let stencil = target.stencil_plane().unwrap_or_default();
    for (address, size) in [(depth, bytes), stencil] {
        if let Err(reason) = rendered.check_memory(address, size) {
            return refuse(format!("{what}: {reason}"));
        }
    }
    let held = read(memory, depth, bytes).map_err(|error| unread(&what, error))?;
    let value = plane_depth(&held, target.layout.format).map_err(|reason| {
        Error::Unsupported(format!("{what}: its depth plane at {depth:#x} {reason}"))
    })?;
    Ok((value, stencil_value(&what, stencil, memory)?))
}

/// The one depth the plane's texels (little-endian) all hold, in [0, 1].
fn plane_depth(held: &[u8], format: Format) -> Result<f32, String> {
    let width = format.texel_bytes() as usize;
    let first = held.get(..width).ok_or("is empty")?;
    if let Some(at) = held.chunks_exact(width).position(|texel| texel != first) {
        let other = &held[at * width..(at + 1) * width];
        return Err(format!(
            "holds {first:02x?} and, at byte {:#x}, {other:02x?}",
            at * width
        ));
    }
    let depth = match format {
        Format::Depth(3) => f32::from_le_bytes([first[0], first[1], first[2], first[3]]),
        Format::Depth(1) => f32::from(u16::from_le_bytes([first[0], first[1]])) / 65535.0,
        other => return Err(format!("is {other:?}, not Z_32_FLOAT or Z_16")),
    };
    match (0.0..=1.0).contains(&depth) {
        true => Ok(depth),
        false => Err(format!("holds the depth {depth}, outside [0, 1]")),
    }
}

#[cfg(test)]
#[path = "tests/depth_plane.rs"]
mod tests;
