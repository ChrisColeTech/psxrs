//! The wave-model stream as the host's reads and writes of guest memory see it
//! (docs/waves/W3.md §3): shared by the runner, which records and sends runs, and the
//! executor's memory, which asks before the host touches guest memory. A host read waits for
//! the runs in flight only when they may write what it reads; a host write waits for them
//! whenever any is in flight, since what they read is not bounded.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::wave_stream::WaveStream;
use crate::model::Error;
use crate::services::executor::DeviceWrites;

#[derive(Default)]
pub(crate) struct WaveFlight(Mutex<Option<WaveStream>>);

impl WaveFlight {
    /// The stream, made on first use; the lock is held only while the caller uses it, and
    /// never across a read of guest memory.
    pub(super) fn lock(&self) -> MutexGuard<'_, Option<WaveStream>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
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

    /// What the labels and copies queued after the runs leave at `address`.
    pub fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        let held = self.lock();
        let stream = held.as_ref().filter(|stream| stream.in_flight())?;
        stream.writes.queued_word(address)
    }
}

impl DeviceWrites for WaveFlight {
    fn before_host(&self, address: u64, length: u64, write: bool) -> Result<(), Error> {
        let mut held = self.lock();
        let Some(stream) = held.as_mut().filter(|stream| stream.in_flight()) else {
            return Ok(());
        };
        if write || stream.writes.touch(address, length) {
            if length != u64::MAX {
                super::because(if write { "host write" } else { "host read" });
            }
            stream.retire()?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/wave_flight.rs"]
mod tests;
