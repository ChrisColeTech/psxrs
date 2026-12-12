//! Giving a recorded draw's read buffers back to the pool (`pool.rs`).

use super::Pool;
use crate::services::renderer::request::{Bound, TableEntry, TextureBytes};

impl Pool {
    /// Returns each binding's buffers to the pool, by kind.
    pub fn keep_bound(&mut self, bound: Vec<(u32, Bound)>) {
        for (_, bound) in bound {
            match bound {
                Bound::Storage(bytes) => self.keep_stream_bytes(bytes),
                Bound::Words(bytes) => self.keep(bytes),
                // A kept texture's bytes are the image's, not a read's.
                Bound::Texture(texture) => match texture.bytes {
                    TextureBytes::New(bytes) => self.keep(bytes),
                    TextureBytes::Kept(_) => {}
                },
                Bound::Table(used) => {
                    for change in used.changes {
                        // Only bytes nothing else shares (`kept_prepared.rs`).
                        if let TableEntry::New(texture) = change.entry
                            && let Ok(texture) = std::sync::Arc::try_unwrap(texture)
                            && let TextureBytes::New(bytes) = texture.bytes
                        {
                            self.keep(bytes);
                        }
                    }
                }
                Bound::Target(..)
                | Bound::Attachment(_)
                | Bound::Stored(..)
                | Bound::Gds(_)
                | Bound::Sampler(_)
                | Bound::Guest(..) => {}
                // The read's bytes are back after the image was made of a copy.
                Bound::StorageImage(spec) => self.keep(spec.bytes),
            }
        }
    }
}
