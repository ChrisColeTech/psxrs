//! Compute sampled texels retained by T# and a write-watch stamp taken before their read.
//! Unchanged memory reuses the same levels; unknown/changed memory is read and compared.
//! GuestAccess orders the watch/read against pending device writes. Checking mode reads even
//! unchanged entries and refuses a stale hit, rather than hiding an invalidation error.

use std::sync::Arc;

use os::{GuestAccess, watch::Stamp};

use crate::constants::objects::{KEPT_WAVE_TEXEL_BYTES, TEXEL_WATCH_DISAGREEMENT};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::measured::draw_path::{self, Part};

#[path = "texel_check.rs"]
mod check;
#[path = "wave_texel_patch.rs"]
mod patch;

/// Every level's texels from the surface's guest bytes, as `gfx10::dispatch_images::texels`
/// gives them.
fn detiled(texture: &Texture, raw: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    let surface = texture.surface()?;
    let levels = surface.layout()?.levels;
    (levels.iter())
        .map(|level| surface.read_level(raw, level, 0))
        .collect()
}

struct Entry {
    texture: Texture,
    raw: Vec<u8>,
    levels: Arc<Vec<Vec<u8>>>,
    stamp: Option<Stamp>,
    /// When it was last answered, for the least recent to go first.
    used: u64,
}

#[derive(Default)]
pub(crate) struct TexelCache {
    entries: Vec<Entry>,
    /// The bytes the entries keep (`Entry::bytes`), kept as they come and go.
    bytes: usize,
    scratch: Vec<u8>,
    clock: u64,
    /// Answers that compared equal, and reads that made levels (for a trace).
    pub same: u64,
    pub made: u64,
}

impl TexelCache {
    /// The levels of `texture`, whose surface is `bytes` long, as its guest memory holds them.
    pub(crate) fn levels(
        &mut self,
        texture: &Texture,
        bytes: u64,
        guest: &dyn GuestAccess,
    ) -> Result<Arc<Vec<Vec<u8>>>, Error> {
        let check = check::checking();
        draw_path::timed(Part::ComputeTexels, || {
            self.levels_checked(texture, bytes, guest, check)
        })
    }

    fn levels_checked(
        &mut self,
        texture: &Texture,
        bytes: u64,
        guest: &dyn GuestAccess,
        checking: bool,
    ) -> Result<Arc<Vec<Vec<u8>>>, Error> {
        let length = usize::try_from(bytes).unwrap_or(usize::MAX);
        let found = self
            .entries
            .iter()
            .position(|it| it.texture == *texture && it.raw.len() == length);
        let since = found.and_then(|index| self.entries[index].stamp);
        let watched = guest.watch(texture.address, bytes, since);
        let reuse = since.is_some() && watched.unchanged && watched.stamp.is_some();
        self.clock += 1;
        if let Some(index) = found.filter(|_| reuse && !checking) {
            let entry = &mut self.entries[index];
            entry.used = self.clock;
            entry.stamp = watched.stamp;
            self.same += 1;
            draw_path::texels(0, true, false);
            return Ok(Arc::clone(&entry.levels));
        }
        // Changed, with the kept bytes' look known: only what was written since is read.
        if let (Some(index), Some(since), Some(stamp), false) =
            (found, since, watched.stamp, checking)
            && let Some(levels) = self.patched(index, (since, stamp), guest)?
        {
            return Ok(levels);
        }
        self.scratch.resize(length, 0);
        guest.read(texture.address, &mut self.scratch)?;
        draw_path::texels(bytes, false, reuse && checking);
        if checking && reuse && found.is_some_and(|index| self.entries[index].raw != self.scratch) {
            return Err(Error::Guest(format!(
                "{TEXEL_WATCH_DISAGREEMENT} at {:#x}+{bytes:#x}",
                texture.address
            )));
        }
        let found = self.entries.iter_mut().find(|it| it.texture == *texture);
        if let Some(entry) = found.filter(|it| it.raw == self.scratch) {
            entry.used = self.clock;
            entry.stamp = watched.stamp;
            self.same += 1;
            return Ok(Arc::clone(&entry.levels));
        }
        let levels = Arc::new(detiled(texture, &self.scratch)?);
        self.made += 1;
        let raw = std::mem::take(&mut self.scratch);
        let (texture, used) = (*texture, self.clock);
        let levels_kept = Arc::clone(&levels);
        self.admit(Entry {
            texture,
            raw,
            levels: levels_kept,
            stamp: watched.stamp,
            used,
        });
        Ok(levels)
    }

    /// Keeps `entry` in place of any other of its T#, then lets the least recently answered
    /// go until the kept bytes fit.
    fn admit(&mut self, entry: Entry) {
        let mut freed = 0;
        self.entries.retain(|it| {
            let other = it.texture != entry.texture;
            freed += if other { 0 } else { it.bytes() };
            other
        });
        self.bytes = self.bytes - freed + entry.bytes();
        self.entries.push(entry);
        while self.bytes > KEPT_WAVE_TEXEL_BYTES && self.entries.len() > 1 {
            let oldest = (self.entries.iter().enumerate())
                .min_by_key(|(_, it)| it.used)
                .map(|(at, _)| at);
            let Some(at) = oldest else { break };
            self.bytes -= self.entries.swap_remove(at).bytes();
        }
    }
}

impl Entry {
    /// What it keeps: the guest bytes and every detiled level made from them.
    fn bytes(&self) -> usize {
        let levels = self.levels.iter().map(Vec::len).sum::<usize>();
        self.raw.len() + levels
    }
}

#[cfg(test)]
#[path = "tests/wave_texel_bytes.rs"]
mod bytes_tests;
#[cfg(test)]
#[path = "tests/wave_texels.rs"]
mod tests;
