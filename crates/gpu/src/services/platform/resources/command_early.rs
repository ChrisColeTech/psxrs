//! A recording submitted ahead of the main one in the same `vkQueueSubmit`, in a batch that
//! doesn't wait for the main batch's semaphore: a present's retained-image fill doesn't wait
//! for the swapchain image (P07b, lane 3's Tetris present finding). One fence covers both.
use super::{Commands, Error, vk, vk_error};

impl Commands {
    /// As `run`, with `early` recorded into the early buffer, which the same submission runs
    /// first, waiting for nothing. Both recordings are handed `state` in turn.
    pub fn run_split<S, T>(
        &mut self,
        (wait, signal): (Option<vk::Semaphore>, Option<vk::Semaphore>),
        state: &mut S,
        early: impl FnOnce(vk::CommandBuffer, &mut S),
        record: impl FnOnce(vk::CommandBuffer, &mut S) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.check()?;
        let buffer = self.early_buffer()?;
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let device = &self.context.device;
        // SAFETY: the early buffer is idle: every earlier submission of it was waited for.
        unsafe { device.begin_command_buffer(buffer, &begin) }
            .map_err(|error| vk_error("command-buffer begin", error))?;
        early(buffer, state);
        // SAFETY: recording began above.
        unsafe { device.end_command_buffer(buffer) }
            .map_err(|error| vk_error("command-buffer end", error))?;
        self.early_recorded = true;
        let result = self.run(wait, signal, |buffer| record(buffer, state));
        // Sent with the main recording, or never: a later submission doesn't carry it.
        self.early_recorded = false;
        result
    }

    fn early_buffer(&mut self) -> Result<vk::CommandBuffer, Error> {
        if let Some(buffer) = self.early {
            return Ok(buffer);
        }
        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        // SAFETY: the pool is live; it frees the buffer when it is destroyed in Drop.
        let buffer = unsafe { self.context.device.allocate_command_buffers(&allocate) }
            .map_err(|error| vk_error("command-buffer allocation", error))?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Driver("no command buffer was allocated".into()))?;
        self.early = Some(buffer);
        Ok(buffer)
    }
}
