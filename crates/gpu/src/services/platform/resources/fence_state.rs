//! Generation state shared by the real Vulkan fence and the CPU failure fixtures.
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::platform::in_flight::probe::{Generation, Proof};
use std::time::{Duration, Instant};

/// Readiness is not proof: a failed proxy must not complete its dependants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Pending,
    Signalled,
    Failed,
}

#[derive(Default)]
pub(super) struct State {
    sent: u64,
    completed: u64,
    pub failed: bool,
    pub waited: Duration,
    proof: Proof,
}

impl State {
    pub fn idle(&self) -> bool {
        !self.failed && self.sent == self.completed
    }

    /// The generation last armed.
    pub fn sent(&self) -> u64 {
        self.sent
    }

    pub fn track(&mut self, handle: u64, enabled: bool) -> Proof {
        if !enabled {
            return None;
        }
        self.proof = Some(Generation::new(handle, self.sent));
        self.proof.clone()
    }

    pub fn proof(&self) -> Proof {
        self.proof.clone()
    }

    pub fn fail(&mut self) {
        self.failed = true;
        if let Some(proof) = &self.proof {
            proof.note(self.sent, "submission failed");
        }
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
        self.proof = None;
        self.waited = Duration::ZERO;
        Ok(serial)
    }

    /// Keep the same failure gate as wait, even for a proxy of an old generation.
    /// Historical observations survive independently in the generation tickets.
    pub fn poll(&mut self, serial: u64, query: impl FnOnce() -> Outcome) -> Outcome {
        if self.failed {
            return Outcome::Failed;
        }
        if serial != 0 && serial <= self.completed {
            return Outcome::Signalled;
        }
        if serial == 0 || serial != self.sent {
            return Outcome::Failed;
        }
        let outcome = query();
        if let Some(proof) = &self.proof {
            match outcome {
                Outcome::Signalled => proof.note(serial, "signal observed"),
                Outcome::Failed => proof.note(serial, "proxy failed"),
                Outcome::Pending => {}
            }
        }
        if outcome == Outcome::Signalled {
            self.completed = serial;
        }
        outcome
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
        if let Some(proof) = &self.proof {
            proof.note(
                serial,
                if result.is_ok() {
                    "wait succeeded"
                } else {
                    "wait failed"
                },
            );
        }
        if let Err(error) = result {
            self.failed = true;
            return Err(error);
        }
        self.completed = serial;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/fence_generations.rs"]
mod generations;
#[cfg(test)]
#[path = "tests/overlap_fences.rs"]
mod tests;
