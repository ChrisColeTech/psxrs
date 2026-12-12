//! Generation state shared by the real Vulkan fence and the CPU failure fixtures.
use crate::constants::overlap as words;
use crate::model::Error;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct State {
    sent: u64,
    completed: u64,
    pub failed: bool,
    pub waited: Duration,
}

impl State {
    pub fn idle(&self) -> bool {
        !self.failed && self.sent == self.completed
    }

    /// The generation last armed.
    pub fn sent(&self) -> u64 {
        self.sent
    }

    pub fn arm(&mut self, reset: impl FnOnce() -> Result<(), Error>) -> Result<u64, Error> {
        if !self.idle() {
            return Err(Error::Driver(words::BUSY.into()));
        }
        let serial = self
            .sent
            .checked_add(1)
            .ok_or_else(|| Error::Driver(words::SERIAL.into()))?;
        if let Err(error) = reset() {
            self.failed = true;
            return Err(error);
        }
        self.sent = serial;
        self.waited = Duration::ZERO;
        Ok(serial)
    }

    /// Whether `wait(serial)` would return at once: completed, failed or not this generation's
    /// (both errors), or `signalled` says the device is done with it (then it is completed).
    pub fn poll(&mut self, serial: u64, signalled: impl FnOnce() -> bool) -> bool {
        if self.failed || serial <= self.completed || serial != self.sent {
            return true;
        }
        let done = signalled();
        if done {
            self.completed = serial;
        }
        done
    }

    pub fn wait(
        &mut self,
        serial: u64,
        wait: impl FnOnce() -> Result<(), Error>,
    ) -> Result<(), Error> {
        if self.failed {
            return Err(Error::Driver(words::FAILED.into()));
        }
        if serial <= self.completed {
            return Ok(());
        }
        if serial != self.sent {
            return Err(Error::Driver(words::SERIAL.into()));
        }
        let started = Instant::now();
        let result = wait();
        self.waited += started.elapsed();
        if let Err(error) = result {
            self.failed = true;
            return Err(error);
        }
        self.completed = serial;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/overlap_fences.rs"]
mod tests;
