//! Submitting a command buffer: waited for at once (`submit`), or left running until
//! `wait_sent`. A sent buffer isn't recorded again before its wait.

use std::time::Instant;

use ash::vk;

use super::Commands;
use crate::model::Error;
use crate::services::batch_times::Timing;
use crate::services::platform::context::vk_error;

impl Commands {
    /// Submits what was recorded since `begin` and blocks until the device has finished.
    /// **Nothing that was submitted is still running when this returns, even after an
    /// error.**
    pub fn submit(
        &mut self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
    ) -> Result<(), Error> {
        self.send(wait, signal)?;
        self.wait_sent()
    }

    /// Submits what was recorded since `begin` and returns without waiting: the buffer, and
    /// everything its commands use, stay in use until `wait_sent` has returned. After an
    /// error nothing that was submitted is still running.
    pub fn send(
        &mut self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
    ) -> Result<(), Error> {
        if let Some(timestamps) = &self.timestamps {
            timestamps.stop(&self.context.device, self.buffer);
        }
        let start = Instant::now();
        let sent = self.end().and_then(|()| self.queue_submit(wait, signal));
        self.blocked = start.elapsed();
        self.timing = None;
        self.sent = sent.is_ok();
        self.failing(sent)
    }

    /// Blocks until what `send` submitted has finished, and keeps its times: the GPU's, and
    /// how long the CPU was blocked in the submit and in this wait. **Nothing that was
    /// submitted is still running when this returns, even after an error.**
    pub fn wait_sent(&mut self) -> Result<(), Error> {
        let start = Instant::now();
        let finished = self.wait_and_reset();
        self.sent = false;
        let waited = self.blocked + start.elapsed();
        let gpu = self
            .timestamps
            .as_ref()
            .and_then(|it| it.read(&self.context.device));
        self.timing = finished.is_ok().then_some(Timing { gpu, waited });
        self.failing(finished)
    }

    /// The fence `send` signals; it stays unsignalled until the device has finished.
    pub fn fence(&self) -> vk::Fence {
        self.fence
    }

    /// After an error, nothing more is recorded or waited for, and the device is idle.
    fn failing(&mut self, result: Result<(), Error>) -> Result<(), Error> {
        if result.is_err() {
            self.failed = true;
            // This ends at once when the device is lost. Its own error says nothing that the
            // first one doesn't.
            let device = &self.context.device;
            let wait = || {
                // SAFETY: the queue's lock is held around this, as the wait needs.
                unsafe { device.device_wait_idle() }
            };
            let _ = self.context.queue.with(|_| wait());
        }
        result
    }

    /// The fence was given to the submit, so it signals when the device has finished.
    fn wait_and_reset(&self) -> Result<(), Error> {
        let device = &self.context.device;
        // SAFETY: the fence was given to the submit in `send`.
        unsafe {
            device
                .wait_for_fences(&[self.fence], true, u64::MAX)
                .map_err(|error| vk_error("fence wait", error))?;
        }
        // SAFETY: the fence was signalled and nothing else waits for it.
        unsafe { device.reset_fences(&[self.fence]) }
            .map_err(|error| vk_error("fence reset", error))
    }

    fn queue_submit(
        &self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
    ) -> Result<(), Error> {
        let device = &self.context.device;
        let buffers = [self.buffer];
        let waits: Vec<vk::Semaphore> = wait.into_iter().collect();
        let stages = vec![vk::PipelineStageFlags::ALL_COMMANDS; waits.len()];
        let signals: Vec<vk::Semaphore> = signal.into_iter().collect();
        let submit = [vk::SubmitInfo::default()
            .command_buffers(&buffers)
            .wait_semaphores(&waits)
            .wait_dst_stage_mask(&stages)
            .signal_semaphores(&signals)];
        // SAFETY: every array outlives the call; the fence is unsignalled (reset after each
        // wait); the queue's lock is held for the submit.
        let submitted = self
            .context
            .queue
            .with(|queue| unsafe { device.queue_submit(queue, &submit, self.fence) });
        submitted.map_err(|error| vk_error("queue submit", error))
    }
}
