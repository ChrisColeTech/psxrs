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
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::wave_stream::WaveStream;
use crate::model::Error;
use crate::services::completion::Done;
use crate::services::executor::DeviceWrites;
use crate::services::measured::draw_path::{self, Part};

#[derive(Default)]
pub(crate) struct WaveFlight {
    stream: Mutex<Option<WaveStream>>,
    /// Whether the stream had a run recorded or sent when its lock was last let go.
    flying: AtomicBool,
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

    /// Sends the open run, waiting for nothing.
    pub fn send(&self) -> Result<(), Error> {
        self.lock().as_mut().map_or(Ok(()), WaveStream::send)
    }

    /// Every run ended, told and checked (`WaveStream::retire`).
    pub fn retire(&self) -> Result<Option<Duration>, Error> {
        self.lock().as_mut().map_or(Ok(None), WaveStream::retire)
    }

    /// How many retirements there have been (`WaveStream::retired`).
    pub fn retired(&self) -> u64 {
        self.lock().as_ref().map_or(0, |stream| stream.retired)
    }

    /// The next run is submitted only once `draws` are on the queue (FLWIN-REF R4): a dispatch
    /// stores where draws the recorder holds read live, and the queue's order puts them first,
    /// without the command thread waiting for the recorder here. With no stream yet nothing
    /// is open to hold back, so the draws are waited for at once, as before.
    pub fn submit_after(&self, draws: Done) -> Result<(), Error> {
        let mut held = self.lock();
        if let Some(stream) = held.as_mut() {
            stream.after = Some(draws);
            return Ok(());
        }
        drop(held);
        draws.sent()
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
        if let Some(why) = stream.writes.reaches(address, length, write) {
            if length != u64::MAX {
                let cause = if write { "host write" } else { "host read" };
                super::wave_retire_causes::because_unless_named(cause);
            }
            super::wave_retire_causes::detail(why);
            let span = stream.writes.stored_span(address);
            super::wave_retire_causes::reached(address, span.filter(|_| write));
            draw_path::timed(Part::HazardRetire, || stream.retire())?;
        }
        Ok(())
    }

    fn before_label(&self, address: u64, length: u64) -> Result<(), Error> {
        self.label_lands(address, length)
    }
}

/// Before a run with work in it (`begun`) is submitted: the draws it follows (`after`, the
/// latest asked for, which the recorder sends after every earlier one) are on the queue.
pub(super) fn follow(after: &mut Option<Done>, begun: bool) -> Result<(), Error> {
    match after.take_if(|_| begun) {
        Some(draws) => draws.sent(),
        None => Ok(()),
    }
}

impl WaveFlight {
    /// A put-off label whose proof is done (`DeviceWrites::before_label`, FLWIN-REF R2).
    fn label_lands(&self, address: u64, length: u64) -> Result<(), Error> {
        if !self.flying.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut held = draw_path::timed(Part::HazardLock, || self.lock());
        let Some(stream) = held.as_mut().filter(|stream| stream.in_flight()) else {
            return Ok(());
        };
        if let Some(why) = stream.writes.reaches_label(address, length) {
            super::wave_retire_causes::detail(why);
            draw_path::timed(Part::HazardRetire, || stream.retire())?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/wave_flight.rs"]
mod tests;
