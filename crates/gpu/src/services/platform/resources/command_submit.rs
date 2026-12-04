//! Submission and host waiting are separate; only successful waiting permits slot recycling.
use super::{Commands, Done, Error, Timing, vk, vk_error};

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
        let waits = wait.map(|value| [value]);
        let signals = signal.map(|value| [value]);
        let stages = [vk::PipelineStageFlags::ALL_COMMANDS];
        let main = vk::SubmitInfo::default()
            .command_buffers(&buffers)
            .wait_semaphores(waits.as_ref().map_or(&[], |values| values.as_slice()))
            .wait_dst_stage_mask(if wait.is_some() { &stages } else { &[] })
            .signal_semaphores(signals.as_ref().map_or(&[], |values| values.as_slice()));
        // An early recording goes first, in a batch of its own that waits for nothing; the
        // main batch's barriers order after it (submission order). One fence for both.
        let early = self
            .early
            .filter(|_| std::mem::take(&mut self.early_recorded));
        let early = early.map(|buffer| [buffer]);
        let first = early
            .as_ref()
            .map(|it| vk::SubmitInfo::default().command_buffers(it));
        let submit: Vec<vk::SubmitInfo<'_>> = first.into_iter().chain([main]).collect();
        // SAFETY: arrays live through the call, fence is armed and the queue lock covers submit.
        let submitted = self
            .context
            .queue
            .with(|queue| unsafe { device.queue_submit(queue, &submit, self.fence.handle) });
        if let Err(error) = submitted {
            self.failed = true;
            self.fence.fail();
            return Err(vk_error("queue submit", error));
        }
        #[cfg(test)]
        {
            self.submissions += 1;
        }
        Ok(done)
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
