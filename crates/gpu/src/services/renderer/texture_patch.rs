//! A changed texture's bytes, page by page (docs/waves/AUDIT-EXEC.md, page-granular re-reads):
//! when the look says changed and the kept texture has this length and a stamp, only the ranges
//! written since that stamp are read again (`pool::patched`). Pages written with the same bytes
//! leave the kept image in use without making a full copy; otherwise the patched bytes are new
//! bytes. Memory that can't
//! say, and a checking run, go through `whole` (the draw's full read and compare); a checking
//! run also counts whether the patch matched it.

use os::GuestAccess;
use os::watch::Stamp;

use super::super::pool::{Pool, patched};
use super::super::request::{KeptTexture, TextureBytes};
use crate::model::Error;
use crate::services::measured::Kind;
use crate::services::watch_check::{Watching, checking, patched::note_patched};

/// The texture's `count` bytes at `address`. `since` is the kept texture's stamp when the
/// look said changed; `whole` is the full read and compare.
pub(in crate::services::renderer) fn texture_bytes_since(
    kept: Option<KeptTexture>,
    since: Option<Stamp>,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    (address, count): (u64, u64),
    whole: impl FnOnce(Option<KeptTexture>, &mut Pool) -> Result<TextureBytes, Error>,
) -> Result<TextureBytes, Error> {
    let source = kept
        .as_ref()
        .filter(|kept| kept.bytes().len() as u64 == count);
    let found = match (since, source) {
        (Some(since), Some(source)) => {
            let reading = (since, Kind::Textures);
            patched(source.bytes(), (memory, pool), (address, count), reading)?
        }
        _ => None,
    };
    let Some(patch) = found else {
        return whole(kept, pool);
    };
    let at = (address, count);
    if !checking() {
        note_patched(Watching::Textures, None, at);
        if patch.differ.is_empty() {
            pool.keep(patch.bytes);
            if let Some(kept) = kept {
                return Ok(TextureBytes::Kept(kept));
            }
            return whole(None, pool);
        }
        return Ok(TextureBytes::New(patch.bytes));
    }
    let Some(source) = source else {
        return whole(kept, pool);
    };
    let patched = patch.into_bytes(source.bytes());
    let full = whole(kept, pool)?;
    let same = match &full {
        TextureBytes::Kept(kept) => patched == kept.bytes(),
        TextureBytes::New(bytes) => *bytes == patched,
    };
    note_patched(Watching::Textures, Some(same), at);
    pool.keep(patched);
    Ok(full)
}
