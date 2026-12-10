//! Submission and host waiting are separate; only successful waiting permits slot recycling.
use super::{Commands, Done, Error, Timing, vk, vk_error};

#[path = "command_chain.rs"]
mod chain;
use chain::Parts;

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
        let early = early.map(|buffer| [buffer]);
        let fence = self.fence.handle;
        let submitted = self.context.queue.ordered(device, |queue, chain| {
            let parts = Parts::of(wait, signal, chain, early.is_some());
            let mut first_values = vk::TimelineSemaphoreSubmitInfo::default()
                .wait_semaphore_values(&parts.first_values);
            let mut values = vk::TimelineSemaphoreSubmitInfo::default()
                .wait_semaphore_values(&parts.wait_values)
                .signal_semaphore_values(&parts.signal_values);
            let mut submit = Vec::with_capacity(2);
            if let Some(early) = &early {
                let first = vk::SubmitInfo::default()
                    .command_buffers(early)
                    .wait_semaphores(&parts.first_waits)
                    .wait_dst_stage_mask(&parts.first_stages);
                submit.push(first.push_next(&mut first_values));
            }
            let main = vk::SubmitInfo::default()
                .command_buffers(&buffers)
                .wait_semaphores(&parts.waits)
                .wait_dst_stage_mask(&parts.stages)
                .signal_semaphores(&parts.signals);
            submit.push(main.push_next(&mut values));
            // SAFETY: arrays live through the call, the fence is armed and the queue lock
            // covers the submit.
            unsafe { device.queue_submit(queue, &submit, fence) }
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
        self.timing = Some(Timing { gpu, waited });
        self.pending = None;
        Ok(())
    }
}
