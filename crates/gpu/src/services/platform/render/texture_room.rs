//! The texture cache's shared map (`textures.rs`): its lock, the index the interpreter looks
//! in without the device (docs/12 F4), and keeping it within its limit.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::super::kept_texture::{KeptIndex, KeptTexture};
use super::{Held, Textures};
use crate::services::renderer::request::TextureKey;

/// The held textures. A use that panicked left whole entries, so they are used as they are.
pub(super) fn lock<I>(
    held: &Mutex<HashMap<TextureKey, Held<I>>>,
) -> MutexGuard<'_, HashMap<TextureKey, Held<I>>> {
    let map = held.lock().unwrap_or_else(PoisonError::into_inner);
    #[cfg(test)]
    super::kept_texture::locked();
    map
}

impl Textures {
    /// The kept textures, for looks that don't hold the device (`KeptIndex`).
    pub fn index(&self) -> KeptIndex {
        let held = Arc::clone(&self.held);
        KeptIndex::new(move |key| {
            lock(&held).get(key).map(|held| KeptTexture {
                image: Arc::clone(&held.image),
                source: Arc::clone(&held.source),
                stamp: held.stamp,
            })
        })
    }

    /// Lets the longest unused go until the rest fit; a draw that still uses one shares it.
    pub(super) fn make_room(&mut self) {
        let shared = Arc::clone(&self.held);
        let mut held = lock(&shared);
        while self.bytes > self.limit && held.len() > 1 {
            let oldest = held.iter().min_by_key(|(_, held)| held.used);
            let Some(key) = oldest.map(|(key, _)| *key) else {
                return;
            };
            if let Some(old) = held.remove(&key) {
                self.bytes -= old.cost();
            }
        }
    }
}

impl Held {
    /// What it counts against the limit: the host copy of the bytes it was made from, and the
    /// device memory of its image, which on a unified-memory Mac is the process's too.
    pub(super) fn cost(&self) -> u64 {
        cost(self.source.len(), self.image.bytes)
    }
}

/// A held texture's cost from its source length and its image's memory.
fn cost(source: usize, image: u64) -> u64 {
    (source as u64).saturating_add(image)
}

#[cfg(test)]
#[path = "tests/texture_room.rs"]
mod tests;
