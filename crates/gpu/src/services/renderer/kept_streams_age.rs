//! How kept streams (`kept_streams.rs`) let go of ranges before the cache is full. A range is
//! kept by its exact address and length, so a ring of dynamic vertex or index buffers, or a
//! sub-allocator whose ranges shift each frame, leaves a copy at every place it passed; none is
//! asked for again, and before these, all of them stayed until `STREAM_CACHE_BYTES` was used.
//! Now every `STREAM_KEPT_SENDS` sends the ranges no draw used in the last ones are let go, so
//! a ring's old places go within that many sends; the limit (`make_room`) still bounds the
//! rest. Letting go is always safe: the next draw of that range reads it in full and keeps it
//! again. A new range does not let go of the ones it overlaps (`kept_streams.rs`, `keep`).

use super::{KeptStreams, Range};
use crate::constants::{STREAM_CACHE_BYTES, STREAM_KEPT_SENDS};

impl KeptStreams {
    /// A submission was sent. Every `STREAM_KEPT_SENDS` of them, the ranges no draw kept or
    /// shared in the last `STREAM_KEPT_SENDS` are let go.
    pub fn sent(&mut self) {
        self.sends += 1;
        if !self.sends.is_multiple_of(STREAM_KEPT_SENDS) {
            return;
        }
        let since = self.sends - STREAM_KEPT_SENDS;
        let old: Vec<Range> = (self.held.iter())
            .filter(|(_, held)| held.seen < since)
            .map(|(at, _)| *at)
            .collect();
        for at in old {
            self.let_go(at);
        }
    }

    /// Lets go of the kept bytes of exactly `at`, if any.
    pub(super) fn let_go(&mut self, at: Range) {
        if let Some(old) = self.held.remove(&at) {
            self.bytes -= old.cost();
        }
    }

    /// Drops the least used until three quarters of the limit are left, in one pass.
    pub(super) fn make_room(&mut self) {
        let mut by_use: Vec<(u64, Range)> = (self.held.iter())
            .map(|(at, held)| (held.used, *at))
            .collect();
        by_use.sort_unstable();
        for (_, at) in by_use {
            if self.bytes <= STREAM_CACHE_BYTES / 4 * 3 {
                break;
            }
            self.let_go(at);
        }
    }

    /// The bytes it counts against `STREAM_CACHE_BYTES`.
    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

#[cfg(test)]
#[path = "tests/kept_streams_age.rs"]
mod tests;
