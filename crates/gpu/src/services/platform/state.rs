use ash::vk;

use super::context::{Context, vk_error};
use crate::constants::OUTPUT_BYTES;
use crate::model::Error;

pub(super) struct State<'a> {
    pub context: &'a Context,
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
    pub descriptor_layout: vk::DescriptorSetLayout,
    pub descriptor_pool: vk::DescriptorPool,
    pub pipeline_layout: vk::PipelineLayout,
    pub shader: vk::ShaderModule,
    pub pipeline: vk::Pipeline,
    pub command_pool: vk::CommandPool,
    pub fence: vk::Fence,
}

impl<'a> State<'a> {
    pub fn create(context: &'a Context) -> Result<Self, Error> {
        let mut state = Self {
            context,
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            descriptor_layout: vk::DescriptorSetLayout::null(),
            descriptor_pool: vk::DescriptorPool::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            shader: vk::ShaderModule::null(),
            pipeline: vk::Pipeline::null(),
            command_pool: vk::CommandPool::null(),
            fence: vk::Fence::null(),
        };
        state.create_buffer()?;
        Ok(state)
    }

    fn create_buffer(&mut self) -> Result<(), Error> {
        let info = vk::BufferCreateInfo::default()
            .size(OUTPUT_BYTES)
            .usage(vk::BufferUsageFlags::STORAGE_BUFFER)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: info contains no dangling pointers; state owns the returned buffer.
        self.buffer = unsafe { self.context.device.create_buffer(&info, None) }
            .map_err(|error| vk_error("storage-buffer creation", error))?;
        // SAFETY: buffer is live and owned by this device.
        let requirements = unsafe {
            self.context
                .device
                .get_buffer_memory_requirements(self.buffer)
        };
        let required =
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let memory_type = (0..self.context.memory.memory_type_count)
            .find(|index| {
                let supported = requirements.memory_type_bits & (1 << index) != 0;
                let flags = self.context.memory.memory_types[*index as usize].property_flags;
                supported && flags.contains(required)
            })
            .ok_or_else(|| Error::Device {
                index: crate::constants::PHYSICAL_DEVICE_INDEX,
                reason: "no host-visible coherent storage-buffer memory type".into(),
            })?;
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(memory_type);
        // SAFETY: allocation selects a compatible memory type from this physical device.
        self.memory = unsafe { self.context.device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("storage-buffer memory allocation", error))?;
        // SAFETY: memory satisfies this buffer's requirements and offset zero is aligned.
        unsafe {
            self.context
                .device
                .bind_buffer_memory(self.buffer, self.memory, 0)
        }
        .map_err(|error| vk_error("storage-buffer memory binding", error))
    }
}

impl Drop for State<'_> {
    fn drop(&mut self) {
        // SAFETY: handles are either null or owned by this device; destruction order follows use.
        unsafe {
            let device = &self.context.device;
            let _ = self.context.queue.with(|_| device.device_wait_idle());
            device.destroy_fence(self.fence, None);
            device.destroy_command_pool(self.command_pool, None);
            device.destroy_pipeline(self.pipeline, None);
            device.destroy_shader_module(self.shader, None);
            device.destroy_pipeline_layout(self.pipeline_layout, None);
            device.destroy_descriptor_pool(self.descriptor_pool, None);
            device.destroy_descriptor_set_layout(self.descriptor_layout, None);
            device.destroy_buffer(self.buffer, None);
            device.free_memory(self.memory, None);
        }
    }
}
