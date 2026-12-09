//! The wave model's content-compared texel cache (`docs/waves/M7.md` §26): a sampled image's
//! guest bytes are read for every dispatch, as before, but compared with the last read of the
//! same T#; when every byte is the same, the levels made from them last time are answered (the
//! same `Arc`, so the device may keep the image it uploaded them to, `stored.rs`), and the
//! surface is not detiled again. A change anywhere makes the levels again. Nothing is kept on
//! trust: macOS has no write watch, so the comparison is the proof.

use std::sync::Arc;

use os::GuestAccess;

use crate::constants::objects::KEPT_WAVE_TEXEL_BYTES;
use crate::model::Error;
use crate::model::descriptors::Texture;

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
    /// When it was last answered, for the least recent to go first.
    used: u64,
}

#[derive(Default)]
pub(crate) struct TexelCache {
    entries: Vec<Entry>,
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
        let length = usize::try_from(bytes).unwrap_or(usize::MAX);
        self.scratch.resize(length, 0);
        guest.read(texture.address, &mut self.scratch)?;
        self.clock += 1;
        let found = self.entries.iter_mut().find(|it| it.texture == *texture);
        if let Some(entry) = found.filter(|it| it.raw == self.scratch) {
            entry.used = self.clock;
            self.same += 1;
            return Ok(Arc::clone(&entry.levels));
        }
        let levels = Arc::new(detiled(texture, &self.scratch)?);
        self.made += 1;
        self.entries.retain(|it| it.texture != *texture);
        let raw = std::mem::take(&mut self.scratch);
        let (texture, used) = (*texture, self.clock);
        let levels_kept = Arc::clone(&levels);
        self.entries.push(Entry {
            texture,
            raw,
            levels: levels_kept,
            used,
        });
        self.trim();
        Ok(levels)
    }

    /// Lets the least recently answered entries go until the kept bytes fit.
    fn trim(&mut self) {
        let total = |entries: &[Entry]| entries.iter().map(|it| it.raw.len()).sum::<usize>();
        while total(&self.entries) > KEPT_WAVE_TEXEL_BYTES && self.entries.len() > 1 {
            let oldest = (self.entries.iter().enumerate())
                .min_by_key(|(_, it)| it.used)
                .map(|(at, _)| at);
            if let Some(at) = oldest {
                self.entries.swap_remove(at);
            }
        }
    }
}
