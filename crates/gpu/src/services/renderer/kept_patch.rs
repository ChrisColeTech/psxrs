//! Page-granular re-reads (docs/waves/AUDIT-EXEC.md, G47): a kept copy read after the look
//! `since`, with only the ranges memory says were written since then read again after this
//! look, is what a full read after this look returns (`GuestAccess::written_since`). Kept bytes
//! are never changed in place; the patched bytes are a new buffer from the pool.

use os::GuestAccess;
use os::watch::Stamp;

use super::Pool;
use crate::model::Error;
use crate::services::measured::{self, Kind};
use crate::services::renderer::bindings;
use crate::services::watch_check::{self, Watching};

/// Kept bytes with the written ranges read again.
pub(in crate::services::renderer) struct Patch {
    pub bytes: Vec<u8>,
    /// The ranges read again whose bytes differ from the kept ones: (offset, length) in
    /// `bytes`. Empty when the pages were written with the same bytes.
    pub differ: Vec<(usize, usize)>,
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
    let Some(ranges) = memory.written_since(address, count, since) else {
        return Ok(None);
    };
    let mut bytes = pool.take(kept.len());
    bytes.copy_from_slice(kept);
    let mut differ = Vec::new();
    for (start, length) in ranges {
        let offset = start.saturating_sub(address) as usize;
        let end = (offset + length as usize).min(bytes.len());
        if offset >= end {
            continue;
        }
        let part = &mut bytes[offset..end];
        let read = measured::read(kind, start, part.len() as u64, || {
            memory
                .read(start, part)
                .map_err(|error| Error::Guest(error.to_string()))
        });
        if let Err(error) = read {
            pool.keep(bytes);
            return Err(error);
        }
        if *part != kept[offset..end] {
            differ.push((offset, end - offset));
        }
    }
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
    let Some(Patch { bytes: patched, .. }) = patched(kept, (memory, pool), at, (since, kind))?
    else {
        return full(pool);
    };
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
