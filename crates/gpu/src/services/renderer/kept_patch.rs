//! Page-granular re-reads (docs/waves/AUDIT-EXEC.md, G47): a kept copy read after the look
//! `since`, with only the ranges memory says were written since then read again after this
//! look, is what a full read after this look returns (`GuestAccess::written_since`). Kept bytes
//! are immutable. Only an actual difference materializes a full replacement; dirty-but-equal
//! ranges need bounded scratch alone. No compared range is re-read to build that replacement.

use os::GuestAccess;
use os::watch::Stamp;

use super::Pool;
use crate::constants::TEXTURE_BLOCK_BYTES;
use crate::model::Error;
use crate::services::measured::{self, Kind};
use crate::services::renderer::bindings;
use crate::services::watch_check::{self, Watching};

/// Kept bytes with the written ranges read again.
pub(in crate::services::renderer) struct Patch {
    /// Full replacement when any range differed; empty otherwise (keep the original bytes).
    pub bytes: Vec<u8>,
    /// The ranges read again whose bytes differ from the kept ones: (offset, length) in
    /// `bytes`. Empty when the pages were written with the same bytes.
    pub differ: Vec<(usize, usize)>,
}

impl Patch {
    /// Callers needing owned bytes (streams or checking mode) materialize even an equal result.
    pub(in crate::services::renderer) fn into_bytes(self, kept: &[u8]) -> Vec<u8> {
        if self.bytes.is_empty() {
            measured::draw_path::patch_materialized(kept.len());
            kept.to_vec()
        } else {
            self.bytes
        }
    }
}

/// The kept `bytes` of `count` at `address` with the ranges written since `since` read again,
/// or `None` when memory can't say which (read whole). Ranges are clipped to the copy.
pub(in crate::services::renderer) fn patched(
    kept: &[u8],
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    (address, count): (u64, u64),
    (since, kind): (Stamp, Kind),
) -> Result<Option<Patch>, Error> {
    if kept.len() as u64 != count {
        return Ok(None);
    }
    let Some(copy_end) = address.checked_add(count) else {
        return Ok(None);
    };
    let Some(ranges) = memory.written_since(address, count, since) else {
        return Ok(None);
    };
    measured::draw_path::patch_compared(kept.len());
    let mut bytes = Vec::new();
    let mut scratch = Vec::new();
    let mut differ = Vec::new();
    for (start, length) in ranges {
        let mut at = start.max(address);
        let end = start.saturating_add(length).min(copy_end);
        while at < end {
            let length = (end - at).min(TEXTURE_BLOCK_BYTES as u64) as usize;
            if scratch.len() < length {
                pool.keep(scratch);
                scratch = pool.take(length);
            }
            let part = &mut scratch[..length];
            let read = measured::read(kind, at, length as u64, || {
                memory
                    .read(at, part)
                    .map_err(|error| Error::Guest(error.to_string()))
            });
            if let Err(error) = read {
                pool.keep(scratch);
                pool.keep(bytes);
                return Err(error);
            }
            let offset = (at - address) as usize;
            let target = offset..offset + length;
            if *part != kept[target.clone()] {
                if bytes.is_empty() {
                    measured::draw_path::patch_materialized(kept.len());
                    bytes = kept.to_vec();
                }
                differ.push((offset, length));
            }
            if !bytes.is_empty() {
                bytes[target].copy_from_slice(part);
            }
            at += length as u64;
        }
    }
    pool.keep(scratch);
    Ok(Some(Patch { bytes, differ }))
}

/// A changed range's bytes: the `kept` ones (read after the look `since`) patched when memory can
/// say which pages were written, or else a full read. A checking run reads in full as well and
/// counts whether the patched bytes match (`watch_patched.rs`); it uses the full read.
pub(in crate::services::renderer) fn changed_bytes(
    kept: Option<(&[u8], Stamp)>,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    at: (u64, u64),
    (kind, watching, checking): (Kind, Watching, bool),
) -> Result<Vec<u8>, Error> {
    let full = |pool: &mut Pool| bindings::read(kind, (memory, pool), at.0, at.1);
    let Some((kept, since)) = kept else {
        return full(pool);
    };
    let Some(patch) = patched(kept, (memory, pool), at, (since, kind))? else {
        return full(pool);
    };
    let patched = patch.into_bytes(kept);
    if !checking {
        watch_check::patched::note_patched(watching, None, at);
        return Ok(patched);
    }
    let read = full(pool)?;
    watch_check::patched::note_patched(watching, Some(read == patched), at);
    pool.keep(patched);
    Ok(read)
}

#[cfg(test)]
#[path = "tests/kept_patch.rs"]
mod tests;
