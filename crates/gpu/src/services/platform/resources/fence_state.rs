//! Generation state shared by the real Vulkan fence and the CPU failure fixtures.
use crate::constants::overlap as words;
use crate::model::Error;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct State {
    sent: u64,
    /// The generation last proved by the fence: the driver is done with its command buffer and
    /// queries too.
    completed: u64,
    /// The generation whose work the device has ended, as the timeline shows: its results may
    /// be read, its command buffer and queries not yet reused (`reach`).
    reached: u64,
    pub failed: bool,
    pub waited: Duration,
}

impl State {
    /// Whether the generation's work has ended: proved by the timeline or by the fence. An
    /// older generation was proved before the fence was armed again.
    fn ended(&self, serial: u64) -> bool {
        serial <= self.completed.max(self.reached)
    }

    /// As `wait`, for the end of the generation's work alone (`reached`): what the device
    /// wrote may be read, the fence is not waited for.
    pub fn reach(
        &mut self,
        serial: u64,
        wait: impl FnOnce() -> Result<(), Error>,
    ) -> Result<(), Error> {
        if self.failed {
            return Err(Error::Driver(words::FAILED.into()));
        }
        if self.ended(serial) {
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
        self.reached = serial;
        Ok(())
    }

    /// As `poll`, for the end of the generation's work alone (`reach`).
    pub fn poll_reached(&mut self, serial: u64, ended: impl FnOnce() -> bool) -> bool {
        if self.failed || self.ended(serial) || serial != self.sent {
            return true;
        }
        let done = ended();
        if done {
            self.reached = serial;
        }
        done
    }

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
