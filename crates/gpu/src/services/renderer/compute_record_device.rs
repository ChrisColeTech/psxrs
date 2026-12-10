//! **Diagnostic, never for play** (docs/waves/D2.md). With `PSXRS_DIAG_RECORD_DEVICE` set
//! (to anything but `0`; a number `n` above 1 also records every `n`th dispatch) beside
//! `PSXRS_DIAG_COMPUTE_RECORD`, a record's image surfaces hold what the device holds
//! there, not what guest memory holds: each T# that names a drawn target (its colour, depth,
//! or a depth target's stencil plane) or a stored image the device keeps has level 0 read back
//! (`platform/render/diag_read.rs`) and laid out as its T#'s tile mode places it, over the
//! record's blob. On gfx7 those surfaces never reach guest memory (docs/16 §5.2), so without
//! this a record holds zeros where the frame had its depth, stencil and G-buffer.

use std::collections::HashSet;

use os::GuestAccess;
use shader::{DescriptorKind, ShaderBinary};

use super::stages::words_at;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::RenderDevice;

/// The environment variable.
const SWITCH: &str = "PSXRS_DIAG_RECORD_DEVICE";

pub(super) fn wanted() -> bool {
    std::env::var(SWITCH).is_ok_and(|it| it != "0")
}

/// With the switch a number `n` above 1, every `n`th dispatch of a program is recorded too
/// (each replacing the last), so the kept record is from late in the run (the pier).
pub(super) fn every() -> Option<u32> {
    every_of(std::env::var(SWITCH).ok()?)
}

/// Whether program `hash` is recorded: with `PSXRS_DIAG_RECORD_HASHES=<hex>,<hex>` only those.
pub(super) fn chosen(hash: u64) -> bool {
    let Ok(list) = std::env::var("PSXRS_DIAG_RECORD_HASHES") else {
        return true;
    };
    (list.split(',')).any(|it| u64::from_str_radix(it.trim(), 16) == Ok(hash))
}

#[cfg(test)]
#[path = "tests/compute_record_device.rs"]
mod tests;

fn every_of(value: String) -> Option<u32> {
    let n: u32 = value.parse().ok()?;
    (n > 1).then_some(n)
}

/// Puts the device's level 0 of each image `binary` reads over `blobs`, printing what each
/// T# took.
pub(super) fn patch(
    blobs: &mut [(u64, Vec<u8>)],
    (binary, resources): (&ShaderBinary, u32),
    memory: &dyn GuestAccess,
    device: &mut RenderDevice,
) {
    let Ok(reads) = shader::dispatch_reads(binary, resources) else {
        return;
    };
    let user = &binary.registers.user_sgprs;
    let mut seen = HashSet::new();
    for read in reads {
        let (DescriptorKind::Image { .. }, Some(path)) = (read.kind, read.path.as_ref()) else {
            continue;
        };
        let count = read.kind.dwords();
        let Ok(words) = words_at(path, user, memory, count) else {
            continue;
        };
        let mut eight = [0; 8];
        eight[..count].copy_from_slice(&words[..count]);
        let texture = Texture::from_words(eight);
        if !seen.insert(texture.address) {
            continue;
        }
        let at = texture.address;
        match one(blobs, &texture, device) {
            Ok(what) => eprintln!("compute record: T# at {at:#x}: {what}"),
            Err(error) => eprintln!("compute record: T# at {at:#x}: not read: {error}"),
        }
    }
}

/// `texels` (`width` x `height` tight rows of `size`-byte texels) as `columns` x `rows`.
fn fitted(texels: &[u8], (width, height): (u32, u32), level: (u32, u32), size: usize) -> Vec<u8> {
    let (columns, rows) = (level.0 as usize, level.1 as usize);
    let mut out = vec![0; columns * rows * size];
    let row = (width as usize).min(columns) * size;
    for y in 0..(height as usize).min(rows) {
        let from = y * width as usize * size;
        out[y * columns * size..][..row].copy_from_slice(&texels[from..from + row]);
    }
    out
}

fn one(
    blobs: &mut [(u64, Vec<u8>)],
    texture: &Texture,
    device: &mut RenderDevice,
) -> Result<String, Error> {
    let at = texture.address;
    let surface = texture.surface()?;
    let layout = surface.layout()?;
    let level = (layout.levels.first()).ok_or_else(|| Error::Request("no level 0".into()))?;
    let size = u64::from(surface.element_bytes);
    let (texels, what) = match device.sampled_target(at) {
        Some(target) => {
            let stencil = target != at;
            match device.diag_read_target(target, stencil)? {
                Some((texels, texel)) if texel == size => (texels, "drawn target"),
                Some((_, texel)) => {
                    return Ok(format!(
                        "target texel {texel} bytes, T# {size}: kept as memory"
                    ));
                }
                None => return Ok("no such plane: kept as memory".into()),
            }
        }
        None => match device.diag_read_stored(at, size)? {
            Some(texels) => (texels, "kept stored image"),
            None => return Ok("guest memory".into()),
        },
    };
    let shape = (texture.width, texture.height);
    let shown = (level.columns, level.rows);
    let elements = texels.len() / size as usize;
    let wanted = level.columns as usize * level.rows as usize * level.slices as usize;
    if level.slices != 1 || wanted < elements {
        let text = format!("{elements} device texels for a level of {wanted}: kept as memory");
        return Ok(text);
    }
    let device_side = (shape.0, (elements / shape.0.max(1) as usize) as u32);
    let texels = fitted(&texels, device_side, shown, size as usize);
    let mut raw = vec![0; usize::try_from(layout.bytes).unwrap_or(0)];
    read_blobs(blobs, at, &mut raw);
    surface.write_level(&mut raw, level, 0, &texels)?;
    let written = write_blobs(blobs, at, &raw);
    Ok(format!("{what}, {} bytes over the record", written))
}

/// Fills `out` from the blobs over `[at, at + out.len())`.
fn read_blobs(blobs: &[(u64, Vec<u8>)], at: u64, out: &mut [u8]) {
    for (start, bytes) in blobs {
        let low = at.max(*start);
        let high = (at + out.len() as u64).min(*start + bytes.len() as u64);
        if low < high {
            let (to, from) = ((low - at) as usize, (low - *start) as usize);
            let count = (high - low) as usize;
            out[to..to + count].copy_from_slice(&bytes[from..from + count]);
        }
    }
}

/// Puts `raw` over the blobs at `at`; answers the bytes that landed in one.
fn write_blobs(blobs: &mut [(u64, Vec<u8>)], at: u64, raw: &[u8]) -> usize {
    let mut written = 0;
    for (start, bytes) in blobs.iter_mut() {
        let low = at.max(*start);
        let high = (at + raw.len() as u64).min(*start + bytes.len() as u64);
        if low < high {
            let (from, to) = ((low - at) as usize, (low - *start) as usize);
            let count = (high - low) as usize;
            bytes[to..to + count].copy_from_slice(&raw[from..from + count]);
            written += count;
        }
    }
    written
}
