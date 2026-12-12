//! Submission and host waiting are separate; only successful waiting permits slot recycling.
//! A submission's results are waited for (`wait_sent`) apart from its settling (`settle`), which
//! is waited for before its command buffer and queries are used again (docs/waves/FEED-FL.md,
//! change 1); its timestamps are read once it is settled.
use std::time::Duration;

use super::{Commands, Done, Error, Step, Timing, vk, vk_error};
use crate::services::batch_times;
use crate::services::flushes::Flush;

#[path = "command_chain.rs"]
mod chain;
#[path = "command_handoff.rs"]
mod handoff;

impl Commands {
    pub fn send(
        &mut self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
    ) -> Result<Done, Error> {
        self.check()?;
        if let Some(timestamps) = &self.timestamps {
            timestamps.stop(&self.context.device, self.buffer);
        }
        self.end()?;
        let done = self.fence.arm()?;
        self.pending = Some(done.clone());
        let device = &self.context.device;
        let buffers = [self.buffer];
        // An early recording goes first, in a batch of its own; the main batch's barriers
        // order after it (submission order). One fence for both, and the whole submission
        // after the stream's last one on the device (`queue.rs`).
        let early = self
            .early
            .filter(|_| std::mem::take(&mut self.early_recorded));
        let fence = self.fence.handle;
        let submitted = self.context.queue.ordered(device, |queue, chain| {
            crate::services::gpu_gaps::submitted();
            let parts = (chain, wait, signal);
            handoff::submit(device, queue, parts, early, &buffers, fence)
        });
        let submitted =
            submitted.and_then(|it| it.map_err(|error| vk_error("queue submit", error)));
        if let Err(error) = submitted {
            self.failed = true;
            self.fence.fail();
            return Err(error);
        }
        #[cfg(test)]
        {
            self.submissions += 1;
        }
        Ok(done)
    }

    /// Submits what was recorded since `begin` and blocks until the device has finished.
    /// Only Ok proves completion. On Err the best-effort idle result is discarded: callers
    /// must quarantine/fail-stop before releasing anything the submission could reference.
    pub fn submit(
        &mut self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
    ) -> Result<(), Error> {
        self.submit_timed(wait, signal, |_, work| work())
    }

    /// As `submit`, with `time` around each step, for a caller that times them apart.
    pub fn submit_timed(
        &mut self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
        time: impl Fn(Step, &mut dyn FnMut() -> Result<(), Error>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let started = std::time::Instant::now();
        let sent = time(Step::Send, &mut || self.send(wait, signal).map(drop));
        let result = sent.and_then(|()| time(Step::Wait, &mut || self.wait_sent()));
        if result.is_ok()
            && let Some(timing) = &mut self.timing
        {
            timing.waited = started.elapsed();
        }
        super::super::uncertain::synchronous(result, self.pending.is_some())
    }

    /// Whether `settle` would return at once: nothing sent, or the device has ended it and
    /// the driver is done with it (or it failed, which the wait then reports). Waits for
    /// nothing.
    pub fn sent_done(&self) -> bool {
        let ended = self.pending.as_ref().is_none_or(Done::is_done);
        ended && self.fence.settled(self.fence.serial())
    }

    /// Waits until the device has ended the last submission: what it wrote may be read. Its
    /// command buffer is not used again before `settle`; its times are the caller's
    /// (`take_timing`, `count_timing`) once they can be read.
    pub fn wait_sent(&mut self) -> Result<(), Error> {
        self.results()?;
        // Settled already: its times are read now.
        match self.unsettled {
            Some((serial, ..)) if self.fence.settled(serial) => self.settle(),
            _ => Ok(()),
        }
    }

    fn results(&mut self) -> Result<(), Error> {
        self.check()?;
        self.handed_over()?;
        let Some(done) = &self.pending else {
            return Ok(());
        };
        if let Err(error) = done.wait() {
            self.failed = true;
            return Err(error);
        }
        let waited = self.fence.waited()?;
        self.unsettled = Some((self.fence.serial(), waited, None));
        self.timing = None;
        self.pending = None;
        Ok(())
    }

    /// Waits until the driver is done with the last submission's command buffer and queries
    /// too (its fence, the last one's of the submissions it was joined with), before they are
    /// used again, and reads its timestamps: after the fence they are complete on MoltenVK,
    /// which fills them from its completion handlers.
    pub fn settle(&mut self) -> Result<(), Error> {
        self.results()?;
        let Some((serial, waited, why)) = self.unsettled else {
            return Ok(());
        };
        if let Err(error) = self.fence.settle(serial) {
            self.failed = true;
            return Err(error);
        }
        self.unsettled = None;
        let device = &self.context.device;
        let gpu = self.timestamps.as_ref().and_then(|it| it.read(device));
        let span = crate::services::gpu_gaps::on()
            .then(|| self.timestamps.as_ref()?.ends(device))
            .flatten();
        let timing = Timing { gpu, waited, span };
        match why {
            Some(why) => batch_times::add(why, timing),
            None => self.timing = Some(timing),
        }
        Ok(())
    }

    /// The last submission's times counted for `why` in the batch times, with `waited` as the
    /// host's wait when given: now, and answered, when they were read at its wait; else once
    /// it is settled (`settle`), the same reads at a later time.
    pub fn count_timing(&mut self, why: Flush, waited: Option<Duration>) -> Option<Timing> {
        if let Some(timing) = self.timing.take() {
            let waited = waited.unwrap_or(timing.waited);
            let timing = Timing { waited, ..timing };
            batch_times::add(why, timing);
            return Some(timing);
        }
        if let Some((_, held, reason)) = &mut self.unsettled {
            *held = waited.unwrap_or(*held);
            *reason = Some(why);
        }
        None
    }
}
