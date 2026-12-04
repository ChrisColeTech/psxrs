//! A texture use with the write watch (READS.md (g)), for both consoles' draws: look before any
//! read; "unchanged" since the look made before the kept bytes were read means memory holds
//! those bytes now (this look listed no page of the range, so its stamp is as good as theirs),
//! and the kept image is used with no read, unless the run is checking
//! (`watch_check`). Any other answer reads and compares in full, through `read`.

use os::GuestAccess;
use os::watch::{Stamp, Watched};

use crate::model::Error;
use crate::services::measured::{Span, spent};
use crate::services::renderer::request::{KeptTexture, TextureBytes};
use crate::services::watch_check::{self, Watching};

/// The bytes of `count` at `address` for a draw, and the stamp of the look made before them.
/// `read` is the use's read and compare, given the kept texture when there is one of that
/// length, and its stamp when the look said changed (so only the pages written since need
/// reading, `texture_patch.rs`).
pub(in crate::services::renderer) fn watched_texture(
    kept: Option<KeptTexture>,
    memory: &dyn GuestAccess,
    (address, count): (u64, u64),
    read: impl FnOnce(Option<KeptTexture>, Option<Stamp>) -> Result<TextureBytes, Error>,
) -> Result<(TextureBytes, Option<Stamp>), Error> {
    let since = since(kept.as_ref(), count);
    let watched = spent(Span::Looks, || memory.watch(address, count, since));
    after_look(kept, watched, (address, count), read)
}

/// The stamp a use of `count` bytes looks since: its kept texture's, when it has that length.
pub(in crate::services::renderer) fn since(
    kept: Option<&KeptTexture>,
    count: u64,
) -> Option<Stamp> {
    let kept = kept.filter(|kept| kept.bytes().len() as u64 == count);
    kept.and_then(KeptTexture::stamp)
}

/// `watched_texture` once its look was made (by itself, or in a draw's batch, S7c-1).
pub(in crate::services::renderer) fn after_look(
    kept: Option<KeptTexture>,
    watched: Watched,
    (address, count): (u64, u64),
    read: impl FnOnce(Option<KeptTexture>, Option<Stamp>) -> Result<TextureBytes, Error>,
) -> Result<(TextureBytes, Option<Stamp>), Error> {
    let kept = kept.filter(|kept| kept.bytes().len() as u64 == count);
    let changed = watched.stamp.is_some() && !watched.unchanged;
    let patch_since = kept
        .as_ref()
        .and_then(KeptTexture::stamp)
        .filter(|_| changed);
    let compared = kept.is_some();
    let kept = match kept {
        Some(kept) if skip(&watched, compared) => {
            watch_check::note_skipped(Watching::Textures);
            return Ok((TextureBytes::Kept(kept), watched.stamp));
        }
        kept => kept,
    };
    let bytes = read(kept, patch_since)?;
    let same = matches!(bytes, TextureBytes::Kept(_));
    let found = (&watched, compared, same);
    watch_check::note(Watching::Textures, found, (address, count));
    Ok((bytes, watched.stamp))
}

fn skip(watched: &Watched, kept: bool) -> bool {
    watch_check::skips(watched, kept, watch_check::checking())
}
