use std::time::{Duration, Instant};

use ash::vk;

use super::Graphics;
use crate::constants::COPY_VERTICES;
use crate::model::Error;
use crate::services::platform::context::vk_error;

/// One layout change of a whole single-level color image.
struct Transition {
    image: vk::Image,
    layouts: (vk::ImageLayout, vk::ImageLayout),
    access: (vk::AccessFlags, vk::AccessFlags),
    stages: (vk::PipelineStageFlags, vk::PipelineStageFlags),
}

fn layers() -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .layer_count(1)
}

impl Graphics<'_> {
    /// # Safety
    /// `command` must be a recording command buffer of this device and the image must be live.
    unsafe fn transition(&self, command: vk::CommandBuffer, transition: &Transition) {
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let barriers = [vk::ImageMemoryBarrier::default()
            .image(transition.image)
            .old_layout(transition.layouts.0)
            .new_layout(transition.layouts.1)
            .src_access_mask(transition.access.0)
            .dst_access_mask(transition.access.1)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .subresource_range(range)];
        let (from, to) = transition.stages;
        let flags = vk::DependencyFlags::empty();
        // SAFETY: the caller guarantees a recording command buffer and a live image.
        unsafe {
            self.context
                .device
                .cmd_pipeline_barrier(command, from, to, flags, &[], &[], &barriers);
        }
    }

    /// Uploads the texels, draws the triangle and copies the target into the staging buffer.
    ///
    /// # Safety
    /// `command` must be a recording command buffer of this device; every handle in self must be
    /// live and stay live until the commands have run.
    unsafe fn record(&self, command: vk::CommandBuffer, descriptor: vk::DescriptorSet) {
        use vk::{AccessFlags as Access, ImageLayout as Layout, PipelineStageFlags as Stage};
        let device = &self.context.device;
        let extent = self.extent();
        let region = [vk::BufferImageCopy::default()
            .image_subresource(layers())
            .image_extent(extent.into())];
        let attachments = [vk::RenderingAttachmentInfo::default()
            .image_view(self.target_view)
            .image_layout(Layout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)];
        let rendering = vk::RenderingInfo::default()
            .render_area(vk::Rect2D::default().extent(extent))
            .layer_count(1)
            .color_attachments(&attachments);
        let steps = [
            Transition {
                image: self.source,
                layouts: (Layout::UNDEFINED, Layout::TRANSFER_DST_OPTIMAL),
                access: (Access::empty(), Access::TRANSFER_WRITE),
                stages: (Stage::TOP_OF_PIPE, Stage::TRANSFER),
            },
            Transition {
                image: self.source,
                layouts: (
                    Layout::TRANSFER_DST_OPTIMAL,
                    Layout::SHADER_READ_ONLY_OPTIMAL,
                ),
                access: (Access::TRANSFER_WRITE, Access::SHADER_READ),
                stages: (Stage::TRANSFER, Stage::FRAGMENT_SHADER),
            },
            Transition {
                image: self.target,
                layouts: (Layout::UNDEFINED, Layout::COLOR_ATTACHMENT_OPTIMAL),
                access: (Access::empty(), Access::COLOR_ATTACHMENT_WRITE),
                stages: (Stage::TOP_OF_PIPE, Stage::COLOR_ATTACHMENT_OUTPUT),
            },
            Transition {
                image: self.target,
                layouts: (
                    Layout::COLOR_ATTACHMENT_OPTIMAL,
                    Layout::TRANSFER_SRC_OPTIMAL,
                ),
                access: (Access::COLOR_ATTACHMENT_WRITE, Access::TRANSFER_READ),
                stages: (Stage::COLOR_ATTACHMENT_OUTPUT, Stage::TRANSFER),
            },
        ];
        let graphics = vk::PipelineBindPoint::GRAPHICS;
        // SAFETY: the caller guarantees the command buffer and handles; the arrays above live
        // through the calls that read them.
        unsafe {
            self.transition(command, &steps[0]);
            let upload = Layout::TRANSFER_DST_OPTIMAL;
            device.cmd_copy_buffer_to_image(command, self.staging, self.source, upload, &region);
            self.transition(command, &steps[1]);
            self.transition(command, &steps[2]);
            device.cmd_begin_rendering(command, &rendering);
            device.cmd_bind_pipeline(command, graphics, self.pipeline);
            let layout = self.pipeline_layout;
            device.cmd_bind_descriptor_sets(command, graphics, layout, 0, &[descriptor], &[]);
            device.cmd_draw(command, COPY_VERTICES, 1, 0, 0);
            device.cmd_end_rendering(command);
            self.transition(command, &steps[3]);
            let download = Layout::TRANSFER_SRC_OPTIMAL;
            device.cmd_copy_image_to_buffer(command, self.target, download, self.staging, &region);
        }
    }

    /// Records and submits the copy; returns the time from submission to fence completion.
    pub(super) fn draw(&mut self, descriptor: vk::DescriptorSet) -> Result<Duration, Error> {
        let context = self.context;
        let device = &context.device;
        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(context.queue_family)
            .flags(vk::CommandPoolCreateFlags::TRANSIENT);
        // SAFETY: the queue family belongs to this device.
        self.command_pool = unsafe { device.create_command_pool(&pool_info, None) }
            .map_err(|error| vk_error("command-pool creation", error))?;
        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        // SAFETY: the pool is live and belongs to this device.
        let commands = unsafe { device.allocate_command_buffers(&allocate) }
            .map_err(|error| vk_error("command-buffer allocation", error))?;
        let command = commands
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("command allocation returned no buffer".into()))?;
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: the buffer is in the initial state; record's handles are owned by self, which
        // outlives the fence wait below.
        unsafe {
            device
                .begin_command_buffer(command, &begin)
                .map_err(|error| vk_error("command-buffer begin", error))?;
            self.record(command, descriptor);
            device
                .end_command_buffer(command)
                .map_err(|error| vk_error("command-buffer end", error))?;
        }
        // SAFETY: the create info has no pointers.
        self.fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }
            .map_err(|error| vk_error("draw-fence creation", error))?;
        let command_buffers = [command];
        let submits = [vk::SubmitInfo::default().command_buffers(&command_buffers)];
        let started = Instant::now();
        // SAFETY: the queue, command buffer and fence are live; the queue's lock is held.
        let submitted = context
            .queue
            .with(|queue| unsafe { device.queue_submit(queue, &submits, self.fence) });
        submitted.map_err(|error| vk_error("draw submission", error))?;
        // SAFETY: the fence was given to the submit above.
        unsafe {
            device
                .wait_for_fences(&[self.fence], true, u64::MAX)
                .map_err(|error| vk_error("draw fence wait", error))?;
        }
        Ok(started.elapsed())
    }

    /// The render target's bytes, from the staging buffer the draw copied them into.
    pub(super) fn read_target(&self) -> Result<Vec<u8>, Error> {
        let device = &self.context.device;
        let (memory, bytes) = (self.staging_memory, self.byte_count());
        // SAFETY: the memory is host-visible and coherent, and the fence wait has finished.
        let pointer = unsafe { device.map_memory(memory, 0, bytes, vk::MemoryMapFlags::empty()) }
            .map_err(|error| vk_error("read-back mapping", error))?;
        let length = self.request.texels.len();
        // SAFETY: the mapping covers byte_count bytes, equal to texels.len(); the slice is
        // copied before the memory is unmapped.
        let pixels = unsafe {
            let pixels = std::slice::from_raw_parts(pointer.cast::<u8>(), length).to_vec();
            device.unmap_memory(memory);
            pixels
        };
        Ok(pixels)
    }
}
