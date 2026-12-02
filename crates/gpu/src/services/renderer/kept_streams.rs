//! Vertex streams kept between draws for the write watch (READS.md (g)): the bytes of exactly
//! one range, as read after a look, with that look's stamp. A draw whose range the watch calls
//! unchanged since then copies these bytes instead of reading guest memory
//! (`watched_stream`); any other answer reads and compares in full, and keeps what it read.
//! Only a range read after a look that could say anything is kept.

use std::collections::HashMap;

use os::GuestAccess;
use os::watch::Stamp;

use super::Pool;
use crate::constants::STREAM_CACHE_BYTES;
use crate::model::Error;
use crate::services::measured::{Kind, Span, spent};
use crate::services::renderer::bindings::read;
use crate::services::watch_check::{self, Watching};

/// A range: its address and its length.
type Range = (u64, u64);

struct Held {
    bytes: Box<[u8]>,
    stamp: Stamp,
    used: u64,
}

#[derive(Default)]
pub(in crate::services::renderer) struct KeptStreams {
    held: HashMap<Range, Held>,
    bytes: usize,
    uses: u64,
}

impl KeptStreams {
    /// The look made before the kept bytes of exactly `at` were read, when they are kept.
    pub fn since(&self, at: Range) -> Option<Stamp> {
        self.held.get(&at).map(|held| held.stamp)
    }

    /// Copies the kept bytes of `at` into `into` (of their length), which now go with
    /// `stamp`. False, with nothing copied, when they aren't kept.
    pub fn copy(&mut self, at: Range, into: &mut [u8], stamp: Stamp) -> bool {
        self.uses += 1;
        match self.held.get_mut(&at) {
            Some(held) if held.bytes.len() == into.len() => {
                into.copy_from_slice(&held.bytes);
                (held.stamp, held.used) = (stamp, self.uses);
                true
            }
            _ => false,
        }
    }

    /// Whether the kept bytes of `at` are `bytes`.
    pub fn same(&self, at: Range, bytes: &[u8]) -> bool {
        self.held.get(&at).is_some_and(|held| *held.bytes == *bytes)
    }

    /// Keeps `bytes`, read for `at` after the look `stamp`: only the stamp when the kept ones
    /// are the `same`, or a copy. A range of more than a quarter of the limit isn't kept.
    pub fn keep(&mut self, at: Range, bytes: &[u8], same: bool, stamp: Stamp) {
        self.uses += 1;
        if same && let Some(held) = self.held.get_mut(&at) {
            (held.stamp, held.used) = (stamp, self.uses);
            return;
        }
        if let Some(old) = self.held.remove(&at) {
            self.bytes -= old.bytes.len();
        }
        if bytes.len() > STREAM_CACHE_BYTES / 4 {
            return;
        }
        let held = Held {
            bytes: bytes.into(),
            stamp,
            used: self.uses,
        };
        self.bytes += held.bytes.len();
        self.held.insert(at, held);
        if self.bytes > STREAM_CACHE_BYTES {
            self.make_room();
        }
    }

    /// Drops the least used until three quarters of the limit are left, in one pass.
    fn make_room(&mut self) {
        let mut by_use: Vec<(u64, Range, usize)> = self
            .held
            .iter()
            .map(|(at, held)| (held.used, *at, held.bytes.len()))
            .collect();
        by_use.sort_unstable();
        for (_, at, length) in by_use {
            if self.bytes <= STREAM_CACHE_BYTES / 4 * 3 {
                break;
            }
            self.held.remove(&at);
            self.bytes -= length;
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.held.len()
    }
}

/// A stream's `count` bytes at `address`: the kept ones when the watch says they are unchanged
/// (and the run isn't `checking`), or a read, compared with the kept ones and counted, which
/// is then kept.
pub(in crate::services::renderer) fn watched_stream(
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    (address, count): Range,
    checking: bool,
) -> Result<Vec<u8>, Error> {
    let at = (address, count);
    let since = pool.streams.since(at);
    let watched = spent(Span::Looks, || memory.watch(address, count, since));
    let kept = since.is_some();
    if let Some(stamp) = watched
        .stamp
        .filter(|_| watch_check::skips(&watched, kept, checking))
    {
        let copied = spent(Span::KeptCopies, || {
            let mut bytes = pool.take(count as usize);
            if pool.streams.copy(at, &mut bytes, stamp) {
                return Some(bytes);
            }
            pool.keep(bytes);
            None
        });
        if let Some(bytes) = copied {
            watch_check::note_skipped(Watching::Streams);
            return Ok(bytes);
        }
    }
    let bytes = read(Kind::Streams, (memory, pool), address, count)?;
    let same = kept && pool.streams.same(at, &bytes);
    watch_check::note(Watching::Streams, (&watched, kept, same), at);
    if let Some(stamp) = watched.stamp {
        pool.streams.keep(at, &bytes, same, stamp);
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "tests/kept_streams.rs"]
mod tests;
