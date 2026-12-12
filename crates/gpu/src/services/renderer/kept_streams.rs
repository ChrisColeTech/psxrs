//! Vertex streams kept between draws for the write watch (READS.md (g)): the bytes of exactly
//! one range, as read after a look, with that look's stamp. A draw whose range the watch calls
//! unchanged since then is handed these bytes, shared with no copy, instead of reading guest
//! memory (`watched_stream`); any other answer reads and compares in full, and keeps what it
//! read.
//! Only a range read after a look that could say anything is kept.

use std::sync::Arc;

use os::GuestAccess;
use os::watch::Stamp;

use super::Pool;
use crate::constants::STREAM_CACHE_BYTES;
use crate::model::Error;
use crate::services::kept::KeyMap;
use crate::services::measured::{Kind, Span, spent};
use crate::services::renderer::bindings::read;
use crate::services::renderer::request::StreamBytes;
use crate::services::watch_check::{self, Watching};

/// A range: its address and its length.
type Range = (u64, u64);

#[path = "kept_streams_age.rs"]
mod age;
#[path = "kept_derived.rs"]
mod derived;

struct Held {
    bytes: Arc<[u8]>,
    stamp: Stamp,
    used: u64,
    /// The send it was last kept or shared in (`kept_streams_age.rs`).
    seen: u64,
    /// What was worked out from these exact bytes (`kept_derived.rs`): it goes when they do.
    derived: derived::Derived,
}

impl Held {
    /// What it costs against `STREAM_CACHE_BYTES`: its bytes and what was worked out from them.
    fn cost(&self) -> usize {
        self.bytes.len() + self.derived.bytes()
    }
}

#[derive(Default)]
pub(in crate::services::renderer) struct KeptStreams {
    /// By exact range, in a hash map: a draw asks several times for each of its ranges, and a
    /// search of an ordered map of the whole cache's ranges was 7 of 81 command-thread samples
    /// at First Light's pier (FLWIN-DRAW D4). Nothing asks for ranges in order.
    held: KeyMap<Range, Held>,
    bytes: usize,
    uses: u64,
    /// The submissions sent so far.
    sends: u64,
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
        (held.stamp, held.used, held.seen) = (stamp, self.uses, self.sends);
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
    /// are the `same`, or a copy. Ranges it overlaps stay: draws in different submissions often
    /// read overlapping slices of one buffer, and letting go of them read, uploaded and
    /// watched each again at every draw (First Light's pier, 5x the stream work). Ranges age
    /// out by sends instead (`kept_streams_age.rs`). A range of more than a quarter of the
    /// limit isn't kept.
    pub fn keep(&mut self, at: Range, bytes: &[u8], same: bool, stamp: Stamp) {
        self.uses += 1;
        if same && let Some(held) = self.held.get_mut(&at) {
            (held.stamp, held.used, held.seen) = (stamp, self.uses, self.sends);
            return;
        }
        self.let_go(at);
        if bytes.len() > STREAM_CACHE_BYTES / 4 {
            return;
        }
        let held = Held {
            bytes: bytes.into(),
            stamp,
            used: self.uses,
            seen: self.sends,
            derived: derived::Derived::default(),
        };
        self.bytes += held.cost();
        self.held.insert(at, held);
        if self.bytes > STREAM_CACHE_BYTES {
            self.make_room();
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
    let since = pool.kept_for(kind).since(at);
    // The draw's batched answer for exactly this range and stamp, or a look of its own.
    let watched = pool.looks.look(memory, (address, count, since));
    let kept = since.is_some();
    if let Some(stamp) = watched
        .stamp
        .filter(|_| watch_check::skips(&watched, kept, checking))
    {
        let shared = spent(Span::KeptStreams, || pool.kept_for(kind).share(at, stamp));
        if let Some(bytes) = shared {
            watch_check::note_skipped(watching);
            return Ok(StreamBytes::Kept(bytes));
        }
    }
    // Changed since kept bytes: only the pages written since are read again (`kept_patch.rs`).
    let held = pool.kept_for(kind).kept(at).filter(|_| !watched.unchanged);
    let kept_since = since.zip(held.as_deref());
    let patch = kept_since.map(|(since, bytes)| (bytes, since));
    let bytes = match patch {
        Some(patch) => {
            let reading = (kind, watching, checking);
            super::kept_patch::changed_bytes(Some(patch), (memory, pool), at, reading)?
        }
        None => read(kind, (memory, pool), address, count)?,
    };
    let same = kept && pool.kept_for(kind).same(at, &bytes);
    watch_check::note(watching, (&watched, kept, same), at);
    if let Some(stamp) = watched.stamp {
        pool.kept_for(kind).keep(at, &bytes, same, stamp);
    }
    Ok(StreamBytes::Read(bytes))
}

impl Pool {
    /// The kept ranges that reads of `kind` use: copied storage buffers have their own.
    pub(in crate::services::renderer) fn kept_for(&mut self, kind: Kind) -> &mut KeptStreams {
        match kind {
            Kind::Buffers => &mut self.buffers,
            _ => &mut self.streams,
        }
    }
}

#[cfg(test)]
#[path = "tests/kept_streams.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/stream_words.rs"]
mod words_tests;
