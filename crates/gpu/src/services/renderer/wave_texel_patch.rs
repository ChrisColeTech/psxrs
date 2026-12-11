//! A kept surface's guest bytes brought up to date page by page (`kept_patch.rs` does the same
//! for the draws' copies): only the ranges memory says were written since the kept bytes'
//! look are read again (`GuestAccess::written_since`), so a large surface with a few written
//! pages is not read whole at every dispatch that samples it.

use std::sync::Arc;

use os::GuestAccess;
use os::watch::Stamp;

use super::{TexelCache, detiled};
use crate::constants::TEXTURE_BLOCK_BYTES;
use crate::model::Error;
use crate::services::measured::draw_path;

type Levels = Arc<Vec<Vec<u8>>>;

/// What reading the written ranges again found.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct Reread {
    /// Whether any byte read again differs from the kept one (`raw` then holds the new bytes).
    pub differ: bool,
    /// The bytes read from guest memory.
    pub read: u64,
}

/// Reads again into `raw`, the bytes at `address` as they were after the look `since`, every
/// range written since then. `None` when memory can't say which (the caller reads it whole).
/// After an error `raw` may hold some new bytes and some old: the caller must not keep it.
pub(super) fn reread(
    raw: &mut [u8],
    guest: &dyn GuestAccess,
    address: u64,
    since: Stamp,
) -> Result<Option<Reread>, Error> {
    let count = raw.len() as u64;
    let Some(end) = address.checked_add(count) else {
        return Ok(None);
    };
    let Some(ranges) = guest.written_since(address, count, since) else {
        return Ok(None);
    };
    let mut found = Reread {
        differ: false,
        read: 0,
    };
    let mut scratch = vec![0u8; TEXTURE_BLOCK_BYTES.min(raw.len())];
    for (start, length) in ranges {
        let mut at = start.max(address);
        let last = start.saturating_add(length).min(end);
        while at < last {
            let length = (last - at).min(scratch.len() as u64) as usize;
            let part = &mut scratch[..length];
            guest.read(at, part)?;
            found.read += length as u64;
            let offset = (at - address) as usize;
            let kept = &mut raw[offset..offset + length];
            if *kept != *part {
                kept.copy_from_slice(part);
                found.differ = true;
            }
            at += length as u64;
        }
    }
    Ok(Some(found))
}

impl TexelCache {
    /// The levels of the entry at `index`, whose bytes were read after the look `since`, with
    /// its written ranges read again; `stamp` is the look just made. `None` when memory can't
    /// say what was written. Bytes written with what they held keep the same levels, so the
    /// device keeps its image; an entry a read failed on is let go.
    pub(super) fn patched(
        &mut self,
        index: usize,
        (since, stamp): (Stamp, Stamp),
        guest: &dyn GuestAccess,
    ) -> Result<Option<Levels>, Error> {
        let entry = &mut self.entries[index];
        let made = reread(&mut entry.raw, guest, entry.texture.address, since).and_then(|it| {
            let Some(found) = it else {
                return Ok(None);
            };
            if found.differ {
                entry.levels = Arc::new(detiled(&entry.texture, &entry.raw)?);
            }
            Ok(Some(found))
        });
        let found = match made {
            Ok(Some(found)) => found,
            Ok(None) => return Ok(None),
            Err(error) => {
                self.bytes -= self.entries.swap_remove(index).bytes();
                return Err(error);
            }
        };
        draw_path::texels(found.read, false, false);
        match found.differ {
            true => self.made += 1,
            false => self.same += 1,
        }
        (entry.used, entry.stamp) = (self.clock, Some(stamp));
        Ok(Some(Arc::clone(&entry.levels)))
    }
}

#[cfg(test)]
#[path = "tests/wave_texel_patch.rs"]
mod tests;
