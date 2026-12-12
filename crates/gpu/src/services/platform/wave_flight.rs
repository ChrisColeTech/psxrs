//! The wave-model stream as the host's reads and writes of guest memory see it
//! (docs/waves/W3.md §3): shared by the runner, which records and sends runs, and the
//! executor's memory, which asks before the host touches guest memory. A host read waits for
//! the runs in flight only when they may write what it reads; a host write, when they may read
//! or write what it writes (a wave-model dispatch may read any memory; a lane dispatch reads
//! its bindings, L1-GFX7). The executor asks before every read of a descriptor word, tens of
//! thousands of times a frame: with nothing in flight the answer is one atomic load, with no
//! lock and no timer (docs/waves/FPS-FL.md step 4).

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use super::wave_stream::WaveStream;
use crate::model::Error;
use crate::services::executor::DeviceWrites;
use crate::services::measured::draw_path::{self, Part};

/// What settles the work handed off before the open run, before the run is sent
/// (`renderer/dispatch_group.rs`).
pub(crate) type Gate = Arc<dyn Fn() -> Result<(), Error> + Send + Sync>;

#[derive(Default)]
pub(crate) struct WaveFlight {
    stream: Mutex<Option<WaveStream>>,
    /// Whether the stream had a run recorded or sent when its lock was last let go.
    flying: AtomicBool,
    /// Called, without the lock, before the thread recording the open run sends it.
    gate: OnceLock<Gate>,
}

/// The stream, locked. Letting it go notes whether anything is in flight (`flying`).
pub(crate) struct Held<'a> {
    stream: MutexGuard<'a, Option<WaveStream>>,
    flying: &'a AtomicBool,
}

impl Deref for Held<'_> {
    type Target = Option<WaveStream>;
    fn deref(&self) -> &Self::Target {
        &self.stream
    }
}

impl DerefMut for Held<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.stream
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let flying = self.stream.as_ref().is_some_and(WaveStream::in_flight);
        self.flying.store(flying, Ordering::Release);
    }
}

impl WaveFlight {
    /// The stream, made on first use; the lock is held only while the caller uses it, and
    /// never across a read of guest memory.
    pub(super) fn lock(&self) -> Held<'_> {
        let stream = (self.stream.lock()).unwrap_or_else(PoisonError::into_inner);
        // While it is held a run may begin: another thread that asks meanwhile takes the
        // lock, and so waits for the holder.
        self.flying.store(true, Ordering::Release);
        Held {
            stream,
            flying: &self.flying,
        }
    }

    /// From now on `gate` is called before the thread that records the open run sends it:
    /// the draws handed off before the run read their memory first (WAIT-FL step 1).
    pub fn gate(&self, gate: Gate) {
        let _ = self.gate.set(gate);
    }

    /// What was handed off before the open run is settled (`gate`): for the recording thread
    /// before it sends the run, or writes guest memory itself (`compute_state.rs`).
    pub fn gated(&self) -> Result<(), Error> {
        self.gate.get().map_or(Ok(()), |gate| gate())
    }

    /// The stream, locked, for the recording thread to record a dispatch into: a full open
    /// run, which is sent before the next is begun, is gated first (`gated`).
    pub(super) fn lock_to_record(&self) -> Result<Held<'_>, Error> {
        let full = self.lock().as_ref().is_some_and(WaveStream::full);
        if full {
            self.gated()?;
        }
        Ok(self.lock())
    }

    /// Sends the open run, waiting for nothing.
    pub fn send(&self) -> Result<(), Error> {
        self.gated()?;
        self.lock().as_mut().map_or(Ok(()), WaveStream::send)
    }

    /// Every run ended, told and checked (`WaveStream::retire`).
    pub fn retire(&self) -> Result<Option<Duration>, Error> {
        self.gated()?;
        self.lock().as_mut().map_or(Ok(None), WaveStream::retire)
    }

    /// How many retirements there have been (`WaveStream::retired`).
    pub fn retired(&self) -> u64 {
        self.lock().as_ref().map_or(0, |stream| stream.retired)
    }

    /// What the labels and copies queued after the runs leave at `address`.
    pub fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        let held = self.lock();
        let stream = held.as_ref().filter(|stream| stream.in_flight())?;
        stream.writes.queued_word(address)
    }
}

impl DeviceWrites for WaveFlight {
    /// The last run sent, while any is in flight: the queue ran every one before it first.
    fn sent(&self) -> Option<crate::services::completion::Done> {
        if !self.flying.load(Ordering::Acquire) {
            return None;
        }
        let held = self.lock();
        let stream = held.as_ref().filter(|stream| stream.in_flight())?;
        stream.last.clone()
    }

    fn before_host(&self, address: u64, length: u64, write: bool) -> Result<(), Error> {
        // What the last holder of the lock left is what a lock taken now would find; while
        // one holds it, this is set.
        if !self.flying.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut held = draw_path::timed(Part::HazardLock, || self.lock());
        let Some(stream) = held.as_mut().filter(|stream| stream.in_flight()) else {
            return Ok(());
        };
        // Another thread's access (a draw handed off before the open run, a label landing)
        // comes before the open run: it waits only for the runs sent (WAIT-FL step 1).
        if !stream.recording_here() {
            let Some(why) = stream.sent_writes.reaches(address, length, write) else {
                return Ok(());
            };
            caused(why, length, write);
            return draw_path::timed(Part::HazardRetire, || stream.retire_sent());
        }
        let Some(why) = stream.writes.reaches(address, length, write) else {
            return Ok(());
        };
        if stream.open_begun() && self.gate.get().is_some() {
            // The open run is sent: what was handed off before it is settled first, with
            // the lock let go (the binding threads take it).
            drop(held);
            self.gated()?;
            held = draw_path::timed(Part::HazardLock, || self.lock());
        }
        let Some(stream) = held.as_mut() else {
            return Ok(());
        };
        caused(why, length, write);
        draw_path::timed(Part::HazardRetire, || stream.retire())?;
        Ok(())
    }
}

/// Names the retirement a host access makes (`PSXRS_DIAG_RETIRES`).
fn caused(why: &'static str, length: u64, write: bool) {
    if length != u64::MAX {
        let cause = if write { "host write" } else { "host read" };
        super::wave_retire_causes::because_unless_named(cause);
    }
    super::wave_retire_causes::detail(why);
}

#[cfg(test)]
#[path = "tests/wave_flight.rs"]
mod tests;
