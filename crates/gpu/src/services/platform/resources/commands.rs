mod submits;

use std::sync::Arc;
use std::time::Duration;

use ash::vk;

use super::timestamps::Timestamps;
use crate::model::Error;
use crate::services::batch_times::Timing;
use crate::services::platform::context::{Context, vk_error};

/// One command buffer that is recorded, submitted and waited for, one batch at a time. It is
/// recorded again only after its wait.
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
    /// How long the last `send` blocked the CPU.
    blocked: Duration,
    /// Submitted and not yet waited for: the buffer is in use.
    sent: bool,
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
            blocked: Duration::ZERO,
            sent: false,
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
        if self.sent {
            let reason = "a command buffer was to be recorded before its submission finished";
            return Err(Error::Driver(reason.into()));
        }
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

    /// As after a submission that failed.
    #[cfg(test)]
    pub fn fail(&mut self) {
        self.failed = true;
    }
}

impl Drop for Commands {
    fn drop(&mut self) {
        if self.sent {
            // Its own error says nothing more: a failed wait leaves the device idle.
            let _ = self.wait_sent();
        }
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
