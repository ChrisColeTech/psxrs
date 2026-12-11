//! When the device's copies of kept streams (`stream_buffers.rs`) let go of the copies whose
//! bytes nothing else holds. The renderer replaces the kept bytes of a range with a new `Arc`
//! (`renderer/kept_streams.rs`), so a copy of the old bytes can never be bound again; left until
//! the cache is full, those pinned their host bytes and device room for the whole session. They
//! are let go each time the count of copies doubles since the last time, so the work stays
//! proportional to the copies made.

use std::sync::Arc;

use super::StreamBuffers;
use crate::constants::STREAM_PRUNE_LEAST;

impl StreamBuffers {
    /// Lets go of the copies whose bytes nothing else holds and frees the blocks no copy
    /// holds; the next time is when the copies left have doubled. A draw that still holds a
    /// copy keeps its piece, and so its block, until its batch has finished.
    pub(super) fn let_go_unheld(&mut self) {
        let keys = unheld(self.held.iter().map(|(key, entry)| (*key, &entry.bytes)));
        for key in keys {
            if let Some(entry) = self.held.remove(&key) {
                self.bytes -= cost(&entry.bytes, entry.piece.room);
            }
        }
        self.blocks.trim();
        self.prune_at = next_at(self.held.len());
    }
}

/// The keys of the copies whose bytes only the cache holds: no draw can bind those again.
pub(super) fn unheld<'a>(held: impl Iterator<Item = (usize, &'a Arc<[u8]>)>) -> Vec<usize> {
    held.filter(|(_, bytes)| Arc::strong_count(bytes) == 1)
        .map(|(key, _)| key)
        .collect()
}

/// The count of copies at which the next let-go runs: twice those `left`, and never fewer than
/// `STREAM_PRUNE_LEAST`.
pub(super) fn next_at(left: usize) -> usize {
    left.saturating_mul(2).max(STREAM_PRUNE_LEAST)
}

/// What one copy costs against the cache's limit: the device room it takes and the host bytes
/// it pins.
pub(super) fn cost(bytes: &Arc<[u8]>, room: u64) -> u64 {
    room + bytes.len() as u64
}

#[cfg(test)]
#[path = "tests/stream_prune.rs"]
mod tests;
