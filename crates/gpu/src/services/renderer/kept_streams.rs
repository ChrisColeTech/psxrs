//! Vertex streams kept between draws for the write watch (READS.md (g)): the bytes of exactly
//! one range, as read after a look, with that look's stamp. A draw whose range the watch calls
//! unchanged since then is handed these bytes, shared with no copy, instead of reading guest
//! memory (`watched_stream`); any other answer reads and compares in full, and keeps what it
//! read.
//! Only a range read after a look that could say anything is kept.

use std::collections::HashMap;
use std::sync::Arc;

use os::GuestAccess;
use os::watch::Stamp;

use super::Pool;
use crate::constants::STREAM_CACHE_BYTES;
use crate::model::Error;
use crate::services::measured::{Kind, Span, spent};
use crate::services::renderer::bindings::read;
use crate::services::renderer::look_batch::Planned;
use crate::services::renderer::request::StreamBytes;
use crate::services::watch_check::{self, Watching};

/// A range: its address and its length.
type Range = (u64, u64);

#[path = "kept_derived.rs"]
mod derived;

struct Held {
    bytes: Arc<[u8]>,
    stamp: Stamp,
    used: u64,
    /// What was worked out from these exact bytes (`kept_derived.rs`): it goes when they do.
    derived: derived::Derived,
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

    /// The kept bytes of `at`, shared with no copy, which now go with `stamp`; `None` when
    /// they aren't kept. They are never changed in place: keeping other bytes for `at` later
    /// replaces them, and a draw that holds these still holds these.
    pub fn share(&mut self, at: Range, stamp: Stamp) -> Option<Arc<[u8]>> {
        self.uses += 1;
        let held = self.held.get_mut(&at);
        let held = held.filter(|held| held.bytes.len() as u64 == at.1)?;
        (held.stamp, held.used) = (stamp, self.uses);
        Some(Arc::clone(&held.bytes))
    }

    /// The kept bytes of exactly `at`, shared, without counting a use.
    pub fn kept(&self, at: Range) -> Option<Arc<[u8]>> {
        let held = self
            .held
            .get(&at)
            .filter(|held| held.bytes.len() as u64 == at.1);
        held.map(|held| Arc::clone(&held.bytes))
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
            derived: derived::Derived::default(),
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
    reading: (&dyn GuestAccess, &mut Pool),
    at: Range,
    checking: bool,
) -> Result<StreamBytes, Error> {
    let kind = (Kind::Streams, Watching::Streams);
    watched_range(reading, at, (checking, kind))
}

/// As `watched_stream`, for a draw's bytes of another kind (indices, S7c-4), counted as such.
pub(in crate::services::renderer) fn watched_range(
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    (address, count): Range,
    (checking, (kind, watching)): (bool, (Kind, Watching)),
) -> Result<StreamBytes, Error> {
    let at = (address, count);
    let since = pool.streams.since(at);
    let planned = Planned::Range(address, count);
    let watched = pool.looks.look(memory, (address, count, since), planned);
    let kept = since.is_some();
    if let Some(stamp) = watched
        .stamp
        .filter(|_| watch_check::skips(&watched, kept, checking))
    {
        let shared = spent(Span::KeptStreams, || pool.streams.share(at, stamp));
        if let Some(bytes) = shared {
            watch_check::note_skipped(watching);
            return Ok(StreamBytes::Kept(bytes));
        }
    }
    // Changed since kept bytes: only the pages written since are read again (`kept_patch.rs`).
    let held = pool.streams.kept(at).filter(|_| !watched.unchanged);
    let kept_since = since.zip(held.as_deref());
    let patch = kept_since.map(|(since, bytes)| (bytes, since));
    let bytes = match patch {
        Some(patch) => {
            let reading = (kind, watching, checking);
            super::kept_patch::changed_bytes(Some(patch), (memory, pool), at, reading)?
        }
        None => read(kind, (memory, pool), address, count)?,
    };
    let same = kept && pool.streams.same(at, &bytes);
    watch_check::note(watching, (&watched, kept, same), at);
    if let Some(stamp) = watched.stamp {
        pool.streams.keep(at, &bytes, same, stamp);
    }
    Ok(StreamBytes::Read(bytes))
}

#[cfg(test)]
#[path = "tests/kept_streams.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/stream_words.rs"]
mod words_tests;
