use std::sync::Arc;
use std::time::Instant;

use ash::vk;

use super::timestamps::Timestamps;
use crate::model::Error;
use crate::services::batch_times::Timing;
use crate::services::platform::context::{Context, vk_error};

/// One command buffer that is recorded, submitted and waited for, one batch at a time.
pub(in crate::services::platform) struct Commands {
    context: Arc<Context>,
    pool: vk::CommandPool,
    pub buffer: vk::CommandBuffer,
    fence: vk::Fence,
    /// A submission or its wait failed: nothing more is recorded or waited for.
    failed: bool,
    /// Around each recording, when the queue family can write them.
    timestamps: Option<Timestamps>,
    /// The last submit's times, when it worked, until they are taken.
    timing: Option<Timing>,
}

impl Commands {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        let device = &context.device;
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
            fence: vk::Fence::null(),
            failed: false,
            timestamps: None,
            timing: None,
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
        // SAFETY: the fence has no chained structures and is released in Drop.
        created.fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }
            .map_err(|error| vk_error("fence creation", error))?;
        created.timestamps = Timestamps::create(context)?;
        Ok(created)
    }

    /// The last submit's times, once. `None` when it failed or they were taken.
    pub fn take_timing(&mut self) -> Option<Timing> {
        self.timing.take()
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
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: the buffer is idle (every submission is waited for) and its pool allows
        // reset.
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
        if let Some(timestamps) = &self.timestamps {
            timestamps.stop(&self.context.device, self.buffer);
        }
        let submitted = self.end().and_then(|()| self.submit_and_wait(wait, signal));
        self.timing = submitted.as_ref().ok().copied();
        let submitted = submitted.map(drop);
        if submitted.is_err() {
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
        submitted
    }

    /// And its times: the wait is from just before the submit to the fence's signal.
    fn submit_and_wait(
        &self,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
    ) -> Result<Timing, Error> {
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
        let start = Instant::now();
        // SAFETY: every array outlives the call; the fence is unsignalled; the queue's lock is
        // held for the submit.
        let submitted = self
            .context
            .queue
            .with(|queue| unsafe { device.queue_submit(queue, &submit, self.fence) });
        submitted.map_err(|error| vk_error("queue submit", error))?;
        // SAFETY: the fence was given to the submit above.
        unsafe {
            device
                .wait_for_fences(&[self.fence], true, u64::MAX)
                .map_err(|error| vk_error("fence wait", error))?;
        }
        let waited = start.elapsed();
        let gpu = self.timestamps.as_ref().and_then(|it| it.read(device));
        // SAFETY: the fence was signalled and nothing else waits for it.
        unsafe { device.reset_fences(&[self.fence]) }
            .map_err(|error| vk_error("fence reset", error))?;
        Ok(Timing { gpu, waited })
    }

    /// As after a submission that failed.
    #[cfg(test)]
    pub fn fail(&mut self) {
        self.failed = true;
    }
}

impl Drop for Commands {
    fn drop(&mut self) {
        if let Some(timestamps) = &self.timestamps {
            timestamps.destroy(&self.context.device);
        }
        // SAFETY: the handles are owned here and idle: every submission was waited for, and
        // what was only recorded never runs.
        unsafe {
            self.context.device.destroy_fence(self.fence, None);
            self.context.device.destroy_command_pool(self.pool, None);
        }
    }
}
