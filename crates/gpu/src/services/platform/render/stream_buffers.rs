//! The device's copies of kept vertex streams (BATCH.md, W-BATCH (c)). A draw given a kept
//! stream's bytes (`StreamBytes::Kept`) binds a copy of them in the device's own memory, made
//! and uploaded the first time those bytes are drawn, instead of putting them in draw memory,
//! which is the host's: the device then reads them without crossing the bus.
//!
//! A copy belongs to one `Arc` of kept bytes, which are never changed in place: new bytes for a
//! range are a new `Arc`, so a new copy, and **a copy is never written after its upload**. The
//! upload is recorded when the copy is made and sent, without a wait, ahead of the batch that
//! binds it (`stream_uploads.rs`).
//! A draw holds the copy until its batch has finished, so one let go meanwhile lives until then.

use std::collections::HashMap;
use std::sync::Arc;

use crate::constants::STREAM_CACHE_BYTES;
use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Blocks, Piece};
use crate::services::stream_copies;

#[path = "stream_prune.rs"]
mod prune;
#[path = "stream_uploads.rs"]
mod uploads;

struct Entry {
    /// Held, so that no other allocation has its address while the entry exists.
    bytes: Arc<[u8]>,
    piece: Arc<Piece>,
    used: u64,
}

pub(super) struct StreamBuffers {
    /// By the address of the kept bytes.
    held: HashMap<usize, Entry>,
    blocks: Blocks,
    /// The room the copies held take with the host bytes they pin, and the most they may.
    bytes: u64,
    pub(super) limit: u64,
    /// The count of copies at which those nothing else holds are let go (`stream_prune.rs`).
    prune_at: usize,
    uses: u64,
    uploads: uploads::Uploads,
    /// How many copies were uploaded.
    #[cfg(test)]
    pub uploads_made: usize,
}

impl StreamBuffers {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            held: HashMap::new(),
            blocks: Blocks::create(context),
            bytes: 0,
            limit: STREAM_CACHE_BYTES as u64,
            prune_at: prune::next_at(0),
            uses: 0,
            uploads: uploads::Uploads::create(context),
            #[cfg(test)]
            uploads_made: 0,
        })
    }

    /// The device's copy of `bytes`: the one made for this `Arc`, or one made now, which the
    /// device holds once the uploads are sent (`send`).
    pub fn bind(&mut self, bytes: &Arc<[u8]>) -> Result<Arc<Piece>, Error> {
        self.uses += 1;
        let key = Arc::as_ptr(bytes).cast::<u8>() as usize;
        if let Some(entry) = self.held.get_mut(&key)
            && Arc::ptr_eq(&entry.bytes, bytes)
        {
            entry.used = self.uses;
            return Ok(Arc::clone(&entry.piece));
        }
        let piece = Arc::new(self.upload(bytes)?);
        let entry = Entry {
            bytes: Arc::clone(bytes),
            piece: Arc::clone(&piece),
            used: self.uses,
        };
        self.bytes += prune::cost(&entry.bytes, entry.piece.room);
        if let Some(old) = self.held.insert(key, entry) {
            self.bytes -= prune::cost(&old.bytes, old.piece.room);
        }
        if self.bytes > self.limit {
            self.make_room();
        } else if self.held.len() >= self.prune_at {
            self.let_go_unheld();
        }
        Ok(piece)
    }

    /// Lets go of the copies whose bytes nothing else holds (no draw can bring those again),
    /// then of the least used, until three quarters of the limit are left; and frees the
    /// blocks that no copy holds. A draw that still holds a copy keeps it.
    fn make_room(&mut self) {
        let mut by_use: Vec<(bool, u64, usize, u64)> = self
            .held
            .iter()
            .map(|(key, entry)| {
                let wanted = Arc::strong_count(&entry.bytes) > 1;
                let cost = prune::cost(&entry.bytes, entry.piece.room);
                (wanted, entry.used, *key, cost)
            })
            .collect();
        by_use.sort_unstable();
        for (wanted, _, key, cost) in by_use {
            if wanted && self.bytes <= self.limit / 4 * 3 {
                break;
            }
            self.held.remove(&key);
            self.bytes -= cost;
        }
        self.blocks.trim();
        self.prune_at = prune::next_at(self.held.len());
    }

    /// A new piece that holds `bytes` once the uploads are sent.
    fn upload(&mut self, bytes: &[u8]) -> Result<Piece, Error> {
        let piece = self.blocks.take(bytes.len() as u64)?;
        if bytes.is_empty() {
            return Ok(piece);
        }
        let uploads = &mut self.uploads;
        stream_copies::uploaded(bytes.len() as u64, || uploads.copy(bytes, &piece))?;
        #[cfg(test)]
        {
            self.uploads_made += 1;
        }
        Ok(piece)
    }

    /// Sends the uploads recorded since the last send, waiting for nothing. Before a batch
    /// whose draws bind the copies is submitted. When it fails no copy is held: one of them
    /// may never have been written.
    pub fn send(&mut self) -> Result<(), Error> {
        let sent = self.uploads.send();
        if sent.is_err() {
            self.held.clear();
            self.bytes = 0;
        }
        sent
    }

    /// Whether uploads are recorded that `send` has not sent.
    #[cfg(test)]
    pub fn unsent(&self) -> bool {
        self.uploads.is_open()
    }

    /// The copy held for `bytes`, if any. Changes nothing.
    #[cfg(test)]
    pub fn held(&self, bytes: &Arc<[u8]>) -> Option<Arc<Piece>> {
        let key = Arc::as_ptr(bytes).cast::<u8>() as usize;
        let entry = self.held.get(&key)?;
        Arc::ptr_eq(&entry.bytes, bytes).then(|| Arc::clone(&entry.piece))
    }

    /// The blocks of device memory it holds.
    #[cfg(test)]
    pub fn blocks(&self) -> &Blocks {
        &self.blocks
    }
}

#[cfg(test)]
#[path = "tests/stream_buffers.rs"]
mod tests;
