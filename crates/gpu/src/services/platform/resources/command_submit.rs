//! Submission and host waiting are separate; only successful waiting permits slot recycling.
use super::{Commands, Done, Error, Timing, vk, vk_error};

#[path = "command_chain.rs"]
mod chain;
#[path = "command_handoff.rs"]
mod handoff;

impl Commands {
    /// Identity only. Sampling an armed generation neither polls nor proves it.
    pub(in crate::services::platform) fn recording_fence(&self) -> (vk::Fence, u64) {
        (self.fence.handle, self.fence.serial())
    }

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
        let (done, proof) = self.fence.arm()?;
        self.pending = Some(done.clone());
        crate::services::platform::in_flight::sent(self.buffer, &done, proof);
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
            handoff::submit(&self.context, queue, parts, early, &buffers, fence)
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

    /// Whether `wait_sent` would return at once: nothing sent, or the device is done with it
    /// (or failed, which `wait_sent` then reports). Waits for nothing.
    pub fn sent_done(&self) -> bool {
        self.pending.as_ref().is_none_or(Done::is_done)
    }

    pub fn wait_sent(&mut self) -> Result<(), Error> {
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
        let gpu = self
            .timestamps
            .as_ref()
            .and_then(|it| it.read(&self.context.device));
        let span = crate::services::gpu_gaps::on()
            .then(|| self.timestamps.as_ref()?.ends(&self.context.device))
            .flatten();
        self.timing = Some(Timing { gpu, waited, span });
        self.pending = None;
        Ok(())
    }
}
