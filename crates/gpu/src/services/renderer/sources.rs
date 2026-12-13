//! What was made from guest memory, kept with **every byte that was read to make it**. Each
//! use reads the same places again and compares them all, so any write that changed a byte is
//! noticed, whoever made it. The compare is exact (a checksum could miss a change).
//!
//! From `PROGRAM_WATCH_BYTES` read (S7d-2, X9-PREPARE.md), a use first asks the write watch
//! about the range of all its reads since the look made before they were last found equal.
//! "Unchanged" (no page written, no mapping changed) means memory holds those bytes, as for
//! textures and streams (READS.md (g)); every other answer reads and compares in full, and
//! `PSXRS_WATCH_CHECK` always does. Equality is never taken from a hash.

use std::sync::{Arc, Mutex, PoisonError};

use os::watch::Stamp;
use os::{GuestAccess, RegistryError};

use crate::constants::{PREPARE_SCRATCH_BYTES, PROGRAM_WATCH_BYTES};
use crate::model::Error;
use crate::services::measured::{Span, spent};
use crate::services::watch_check::{self, Watching};

#[path = "draw_lru.rs"]
mod draw_lru;
#[path = "source_miss.rs"]
mod miss;
use draw_lru::Store;
use miss::Reason;
pub(super) use miss::{Kind, Trace};

/// A place in guest memory and what it held.
type Read = (u64, Vec<u8>);

struct Source<T> {
    reads: Vec<Read>,
    value: Arc<T>,
    /// The range one look covers (all of its reads), when they are large enough to watch.
    watched: Option<(u64, u64)>,
    /// The look made before its reads were last found equal to `reads`.
    stamp: Mutex<Option<Stamp>>,
}

/// The range of all `reads`, when they hold at least `PROGRAM_WATCH_BYTES`.
fn watched(reads: &[Read]) -> Option<(u64, u64)> {
    let bytes: u64 = reads.iter().map(|(_, held)| held.len() as u64).sum();
    let start = reads.iter().map(|(address, _)| *address).min()?;
    let end = reads
        .iter()
        .map(|(at, held)| at + held.len() as u64)
        .max()?;
    (bytes >= PROGRAM_WATCH_BYTES).then_some((start, end - start))
}

impl<T> Source<T> {
    /// Whether every byte it was made from is as it was: by the write watch, when its range is
    /// watched, it said unchanged and the run isn't checking; otherwise by reading them all.
    fn unchanged(&self, memory: &dyn GuestAccess, scratch: &mut Vec<u8>) -> Result<(), Reason> {
        let Some((address, count)) = self.watched else {
            return unchanged(&self.reads, memory, scratch);
        };
        let mut stamp = self.stamp.lock().unwrap_or_else(PoisonError::into_inner);
        let look = spent(Span::ProgramLooks, || memory.watch(address, count, *stamp));
        if watch_check::skips(&look, true, watch_check::checking()) {
            watch_check::note_skipped(Watching::Programs);
            return Ok(());
        }
        let same = unchanged(&self.reads, memory, scratch);
        let found = (&look, stamp.is_some(), same.is_ok());
        watch_check::note(Watching::Programs, found, (address, count));
        // The look came before these reads, so its stamp is as good as theirs.
        *stamp = if same.is_ok() { look.stamp } else { None };
        same
    }
}

/// Values by the address that they were made from.
pub(super) struct Sources<T>(Store<Source<T>>, Vec<u8>, Option<Box<Trace>>);

/// Guest memory that notes each read.
struct Noting<'a, const COUNT: bool> {
    memory: &'a dyn GuestAccess,
    reads: Mutex<(Vec<Read>, u64)>,
}

impl<const COUNT: bool> GuestAccess for Noting<'_, COUNT> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.memory.read(address, bytes)?;
        let mut guard = self.reads.lock().unwrap_or_else(PoisonError::into_inner);
        let (reads, total) = &mut *guard;
        if COUNT {
            *total += bytes.len() as u64;
        }
        // A program's first words are read again with the rest of it: one read checks both,
        // when they agree. When they don't, both stay, and can't both be found again.
        reads.retain(|(start, held)| *start != address || !bytes.starts_with(held));
        reads.push((address, bytes.to_vec()));
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.memory.write(address, bytes)
    }
}

fn unchanged(
    reads: &[Read],
    memory: &dyn GuestAccess,
    scratch: &mut Vec<u8>,
) -> Result<(), Reason> {
    reads.iter().try_for_each(|(address, held)| {
        let mut temporary = Vec::new();
        let now = if held.len() <= PREPARE_SCRATCH_BYTES {
            &mut *scratch
        } else {
            &mut temporary
        };
        if now.capacity() < held.len() {
            now.reserve_exact(held.len() - now.len());
        }
        now.resize(held.len(), 0);
        let same = match memory.read(*address, now) {
            Err(_) => Err(Reason::ReadFailed),
            Ok(()) if *now != *held => Err(Reason::Changed),
            Ok(()) => Ok(()),
        };
        now.clear();
        if scratch.capacity() > PREPARE_SCRATCH_BYTES {
            *scratch = Vec::new();
        }
        same
    })
}

impl<T> Sources<T> {
    pub(super) fn trace(&mut self) -> &mut Option<Box<Trace>> {
        &mut self.2
    }

    #[cfg(test)]
    pub fn new(limit: usize) -> Self {
        Self(Store::select(limit, &Kind::Draw, None), Vec::new(), None)
    }

    pub fn configured(limit: usize, kind: Kind) -> Self {
        let store = Store::configured(limit, &kind);
        Self(store, Vec::new(), Trace::configured(kind))
    }

    /// The kept value when everything read for it is unchanged, or a new one from `make`,
    /// which may depend only on the address and what it reads. A failure keeps nothing.
    pub fn get(
        &mut self,
        address: u64,
        memory: &dyn GuestAccess,
        make: impl FnOnce(&dyn GuestAccess) -> Result<T, Error>,
    ) -> Result<Arc<T>, Error> {
        let reason = match self.0.get(&address) {
            Some(source) => match source.unchanged(memory, &mut self.1) {
                Ok(()) => return Ok(Arc::clone(&source.value)),
                Err(reason) => reason,
            },
            None => Reason::Absent,
        };
        let source = match self.2.as_deref_mut() {
            Some(trace) => trace.rebuild(&mut self.0, address, reason, memory, make)?,
            None => {
                let (source, _) = rebuild::<false, T>(memory, make);
                self.0.add_observed(address, source?, None)
            }
        };
        Ok(Arc::clone(&source.value))
    }
}

fn rebuild<const COUNT: bool, T>(
    memory: &dyn GuestAccess,
    make: impl FnOnce(&dyn GuestAccess) -> Result<T, Error>,
) -> (Result<Source<T>, Error>, u64) {
    let noting = Noting::<COUNT> {
        memory,
        reads: Mutex::default(),
    };
    let result = make(&noting);
    let (reads, bytes) = noting
        .reads
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    // A new source has no stamp: its first use compares in full, under a look.
    let source = result.map(|value| Source {
        watched: watched(&reads),
        stamp: Mutex::default(),
        reads,
        value: Arc::new(value),
    });
    (source, bytes)
}

#[cfg(test)]
#[path = "tests/sources.rs"]
mod tests;
