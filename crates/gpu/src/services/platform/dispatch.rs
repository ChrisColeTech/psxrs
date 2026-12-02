use std::time::{Duration, Instant};

use ash::vk;

use super::context::vk_error;
use super::state::State;
use crate::constants::{OUTPUT_BYTES, OUTPUT_DWORDS};
use crate::model::Error;

impl State<'_> {
    pub fn dispatch(&mut self, descriptor: vk::DescriptorSet) -> Result<Duration, Error> {
        self.fill_output(u32::MAX)?;
        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(self.context.queue_family)
            .flags(vk::CommandPoolCreateFlags::TRANSIENT);
        // SAFETY: queue family belongs to the logical device.
        self.command_pool = unsafe { self.context.device.create_command_pool(&pool_info, None) }
            .map_err(|error| vk_error("command-pool creation", error))?;
        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        // SAFETY: command pool is live and belongs to this device.
        let commands = unsafe { self.context.device.allocate_command_buffers(&allocate) }
            .map_err(|error| vk_error("command-buffer allocation", error))?;
        let command = commands
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("command allocation returned no buffer".into()))?;
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: command buffer is initial and every bound handle remains live until completion.
        unsafe {
            self.context
                .device
                .begin_command_buffer(command, &begin)
                .map_err(|error| vk_error("command-buffer begin", error))?;
            self.context.device.cmd_bind_pipeline(
                command,
                vk::PipelineBindPoint::COMPUTE,
                self.pipeline,
            );
            self.context.device.cmd_bind_descriptor_sets(
                command,
                vk::PipelineBindPoint::COMPUTE,
                self.pipeline_layout,
                0,
                &[descriptor],
                &[],
            );
            self.context.device.cmd_dispatch(command, 1, 1, 1);
            self.context
                .device
                .end_command_buffer(command)
                .map_err(|error| vk_error("command-buffer end", error))?;
        }
        let fence_info = vk::FenceCreateInfo::default();
        // SAFETY: fence_info has no pointer fields.
        self.fence = unsafe { self.context.device.create_fence(&fence_info, None) }
            .map_err(|error| vk_error("dispatch-fence creation", error))?;
        let command_buffers = [command];
        let submits = [vk::SubmitInfo::default().command_buffers(&command_buffers)];
        let started = Instant::now();
        let device = &self.context.device;
        // SAFETY: queue, command, and fence are live; the queue's lock is held for the submit.
        let submitted = self
            .context
            .queue
            .with(|queue| unsafe { device.queue_submit(queue, &submits, self.fence) });
        submitted.map_err(|error| vk_error("compute queue submission", error))?;
        // SAFETY: the fence was given to the submit above.
        unsafe {
            self.context
                .device
                .wait_for_fences(&[self.fence], true, u64::MAX)
                .map_err(|error| vk_error("compute fence wait", error))?;
        }
        Ok(started.elapsed())
    }

    pub fn read_output(&self) -> Result<Vec<u32>, Error> {
        // SAFETY: memory is host-visible, coherent, bound, and no GPU work remains in flight.
        let pointer = unsafe {
            self.context.device.map_memory(
                self.memory,
                0,
                OUTPUT_BYTES,
                vk::MemoryMapFlags::empty(),
            )
        }
        .map_err(|error| vk_error("output memory mapping", error))?;
        // SAFETY: mapped range covers exactly OUTPUT_DWORDS aligned u32 values.
        let values =
            unsafe { std::slice::from_raw_parts(pointer.cast::<u32>(), OUTPUT_DWORDS) }.to_vec();
        // SAFETY: pointer came from this memory's successful map and is no longer used.
        unsafe { self.context.device.unmap_memory(self.memory) };
        Ok(values)
    }

    fn fill_output(&self, value: u32) -> Result<(), Error> {
        // SAFETY: memory is host-visible and no GPU work has been submitted yet.
        let pointer = unsafe {
            self.context.device.map_memory(
                self.memory,
                0,
                OUTPUT_BYTES,
                vk::MemoryMapFlags::empty(),
            )
        }
        .map_err(|error| vk_error("output initialization mapping", error))?;
        // SAFETY: mapped range covers exactly OUTPUT_DWORDS aligned u32 values.
        unsafe { std::slice::from_raw_parts_mut(pointer.cast::<u32>(), OUTPUT_DWORDS) }.fill(value);
        // SAFETY: pointer came from this memory's successful map and is no longer used.
        unsafe { self.context.device.unmap_memory(self.memory) };
        Ok(())
    }
}
