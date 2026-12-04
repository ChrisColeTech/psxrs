mod draw;
mod images;
mod pipeline;

use ash::vk;

use super::context::Context;
use crate::constants::COPY_TEXEL_BYTES;
use crate::model::{CopyReport, CopyRequest, Error};

/// Everything one full-screen copy owns on the device; dropped in reverse order of use.
pub(super) struct Graphics<'a> {
    context: &'a Context,
    request: CopyRequest<'a>,
    staging: vk::Buffer,
    staging_memory: vk::DeviceMemory,
    source: vk::Image,
    source_memory: vk::DeviceMemory,
    source_view: vk::ImageView,
    target: vk::Image,
    target_memory: vk::DeviceMemory,
    target_view: vk::ImageView,
    sampler: vk::Sampler,
    descriptor_layout: vk::DescriptorSetLayout,
    descriptor_pool: vk::DescriptorPool,
    pipeline_layout: vk::PipelineLayout,
    vertex: vk::ShaderModule,
    pixel: vk::ShaderModule,
    pipeline: vk::Pipeline,
    command_pool: vk::CommandPool,
    fence: vk::Fence,
}

impl<'a> Graphics<'a> {
    fn new(context: &'a Context, request: CopyRequest<'a>) -> Self {
        Self {
            context,
            request,
            staging: vk::Buffer::null(),
            staging_memory: vk::DeviceMemory::null(),
            source: vk::Image::null(),
            source_memory: vk::DeviceMemory::null(),
            source_view: vk::ImageView::null(),
            target: vk::Image::null(),
            target_memory: vk::DeviceMemory::null(),
            target_view: vk::ImageView::null(),
            sampler: vk::Sampler::null(),
            descriptor_layout: vk::DescriptorSetLayout::null(),
            descriptor_pool: vk::DescriptorPool::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            vertex: vk::ShaderModule::null(),
            pixel: vk::ShaderModule::null(),
            pipeline: vk::Pipeline::null(),
            command_pool: vk::CommandPool::null(),
            fence: vk::Fence::null(),
        }
    }

    fn byte_count(&self) -> u64 {
        u64::from(self.request.width) * u64::from(self.request.height) * COPY_TEXEL_BYTES
    }

    fn extent(&self) -> vk::Extent2D {
        vk::Extent2D {
            width: self.request.width,
            height: self.request.height,
        }
    }
}

impl Drop for Graphics<'_> {
    fn drop(&mut self) {
        // SAFETY: handles are null or owned by this device, and no work is in flight after the
        // idle wait; destroying a null handle is defined to do nothing.
        unsafe {
            let device = &self.context.device;
            let _ = self.context.queue.with(|_| device.device_wait_idle());
            device.destroy_fence(self.fence, None);
            device.destroy_command_pool(self.command_pool, None);
            device.destroy_pipeline(self.pipeline, None);
            device.destroy_shader_module(self.vertex, None);
            device.destroy_shader_module(self.pixel, None);
            device.destroy_pipeline_layout(self.pipeline_layout, None);
            device.destroy_descriptor_pool(self.descriptor_pool, None);
            device.destroy_descriptor_set_layout(self.descriptor_layout, None);
            device.destroy_sampler(self.sampler, None);
            device.destroy_image_view(self.target_view, None);
            device.destroy_image_view(self.source_view, None);
            device.destroy_image(self.target, None);
            device.destroy_image(self.source, None);
            device.destroy_buffer(self.staging, None);
            device.free_memory(self.target_memory, None);
            device.free_memory(self.source_memory, None);
            device.free_memory(self.staging_memory, None);
        }
    }
}

/// Draws one full-screen triangle with the given shader pair on physical device 1 and returns
/// the render target's bytes.
pub fn execute_copy(request: CopyRequest<'_>) -> Result<CopyReport, Error> {
    let expected = u64::from(request.width) * u64::from(request.height) * COPY_TEXEL_BYTES;
    if expected == 0 || request.texels.len() as u64 != expected {
        return Err(Error::Request(format!(
            "a {} x {} RGBA8 texture needs {expected} bytes, {} were given",
            request.width,
            request.height,
            request.texels.len()
        )));
    }
    let index = super::device_order::index_of_bus(super::device_order::requested_bus()?)?;
    let context = Context::create(index)?;
    let mut graphics = Graphics::new(&context, request);
    graphics.create_images()?;
    let descriptor = graphics.create_pipeline()?;
    let draw_time = graphics.draw(descriptor)?;
    let pixels = graphics.read_target()?;
    Ok(CopyReport {
        physical_device_index: index,
        device_name: context.device_name()?,
        driver_version: context.properties.driver_version,
        draw_time,
        pixels,
    })
}
