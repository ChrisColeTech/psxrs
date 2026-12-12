use std::sync::Arc;

use ash::vk;

use super::completion::Fence;
use super::timestamps::Timestamps;
use crate::model::Error;
use crate::services::batch_times::Timing;
use crate::services::completion::Done;
use crate::services::platform::context::{Context, vk_error};

#[path = "command_early.rs"]
mod early;
#[path = "command_submit.rs"]
mod submission;

/// A step of a synchronous submit: the queue submit, then the wait for its fence.
pub(in crate::services::platform) enum Step {
    Send,
    Wait,
}

/// One command buffer that is recorded, submitted and waited for, one batch at a time.
pub(in crate::services::platform) struct Commands {
    context: Arc<Context>,
    pool: vk::CommandPool,
    pub buffer: vk::CommandBuffer,
    fence: Arc<Fence>,
    pending: Option<Done>,
    /// A submission or its wait failed: nothing more is recorded or waited for.
    failed: bool,
    /// Around each recording, when the queue family can write them.
    timestamps: Option<Timestamps>,
    /// The last submit's times, when it worked, until they are taken.
    timing: Option<Timing>,
    /// Queue submissions the device accepted, for counting submits per present (P07b).
    #[cfg(test)]
    submissions: u64,
    /// A buffer submitted ahead of `buffer` in its submission (`command_early.rs`), made on
    /// first use, and whether it holds a recording for the next submission.
    early: Option<vk::CommandBuffer>,
    early_recorded: bool,
    /// The answer of a submit made on the submit thread (`command_handoff.rs`).
    /// A submit handed to the submit thread, and whether the queue joins it (`Queue::joins`).
    handed: Option<(std::sync::mpsc::Receiver<Result<(), Error>>, bool)>,
}

impl Commands {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        let device = &context.device;
        let fence = Fence::create(context)?;
        let pool_info = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(context.queue_family);
        // SAFETY: the queue family belongs to this device; the pool is released in Drop.
        let pool = unsafe { device.create_command_pool(&pool_info, None) }
            .map_err(|error| vk_error("command-pool creation", error))?;
        let mut created = Self {
            context: Arc::clone(context),
            pool,
            buffer: vk::CommandBuffer::null(),
            fence,
            pending: None,
            failed: false,
            timestamps: None,
            timing: None,
            #[cfg(test)]
            submissions: 0,
            early: None,
            early_recorded: false,
            handed: None,
        };
        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        // SAFETY: the pool is live; one primary buffer is requested.
        created.buffer = unsafe { device.allocate_command_buffers(&allocate) }
            .map_err(|error| vk_error("command-buffer allocation", error))?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Driver("no command buffer was allocated".into()))?;
        created.timestamps = Timestamps::create(context)?;
        Ok(created)
    }

    /// The last submit's times, once. `None` when it failed or they were taken.
    pub fn take_timing(&mut self) -> Option<Timing> {
        self.timing.take()
    }

    /// Queue submissions the device accepted so far.
    #[cfg(all(test, windows))]
    pub fn submissions(&self) -> u64 {
        self.submissions
    }

    /// Refuses when an earlier submission failed.
    pub fn check(&self) -> Result<(), Error> {
        match self.failed {
            false => Ok(()),
            true => Err(Error::Driver("an earlier submission failed".into())),
        }
    }

    /// Records with `record`, submits (waiting on `wait` at the transfer stage and signalling
    /// `signal`, when given) and blocks until the device has finished.
    pub fn run<T>(
        &mut self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
        record: impl FnOnce(vk::CommandBuffer) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let recorded = record(self.begin()?);
        if recorded.is_err() {
            self.end()?;
            return recorded;
        }
        self.submit(wait, signal)?;
        recorded
    }

    /// Starts recording. What an earlier recording that was never submitted held is dropped.
    pub fn begin(&mut self) -> Result<vk::CommandBuffer, Error> {
        self.check()?;
        if self.pending.is_some() {
            return Err(Error::Driver(crate::constants::overlap::BUSY.into()));
        }
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: pending is empty only before submission or after its successful wait.
        unsafe {
            self.context
                .device
                .begin_command_buffer(self.buffer, &begin)
        }
        .map_err(|error| vk_error("command-buffer begin", error))?;
        if let Some(timestamps) = &self.timestamps {
            timestamps.start(&self.context.device, self.buffer);
        }
        Ok(self.buffer)
    }

    fn end(&self) -> Result<(), Error> {
        // SAFETY: recording began in `begin`.
        unsafe { self.context.device.end_command_buffer(self.buffer) }
            .map_err(|error| vk_error("command-buffer end", error))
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
        super::uncertain::synchronous(result, self.pending.is_some())
    }

    /// As after a submission that failed.
    #[cfg(test)]
    pub fn fail(&mut self) {
        self.failed = true;
    }
}

impl Drop for Commands {
    fn drop(&mut self) {
        if self.wait_sent().is_err() {
            std::mem::forget(Arc::clone(&self.context));
            return;
        }
        if let Some(timestamps) = &self.timestamps {
            timestamps.destroy(&self.context);
        }
        // SAFETY: the handles are owned here and idle: every submission was waited for, and
        // what was only recorded never runs.
        unsafe {
            self.context.device.destroy_command_pool(self.pool, None);
        }
    }
}
