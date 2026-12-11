//! A buffer in the device's own memory that the CPU never maps: what only the device's
//! commands fill and its shaders read (the lane path's scratch ring, `wave_lane_parts.rs`).
//! On a card with memory of its own a shader reads this at the card's speed; memory imported
//! from the host it reads across the bus, access by access (docs/waves/FLWIN.md C1).

use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

pub(in crate::services::platform) struct LocalBuffer {
    context: Arc<Context>,
    pub buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    pub size: u64,
}

impl LocalBuffer {
    pub fn create(
        context: &Arc<Context>,
        size: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, Error> {
        let device = &context.device;
        let size = size.max(1);
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: info has no pointers; the buffer is released below or in Drop.
        let buffer = unsafe { device.create_buffer(&info, None) }
            .map_err(|error| vk_error("buffer creation", error))?;
        let mut created = Self {
            context: Arc::clone(context),
            buffer,
            memory: vk::DeviceMemory::null(),
            size,
        };
        // SAFETY: the buffer was just created on this device.
        let requirements = unsafe { device.get_buffer_memory_requirements(buffer) };
        let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
        let memory_type = context.memory_type(requirements, local)?;
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(memory_type);
        // SAFETY: the memory type was chosen from this buffer's requirements.
        created.memory = unsafe { device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("buffer memory allocation", error))?;
        // SAFETY: the memory satisfies the requirements; offset zero is aligned.
        unsafe { device.bind_buffer_memory(buffer, created.memory, 0) }
            .map_err(|error| vk_error("buffer memory binding", error))?;
        Ok(created)
    }
}

impl Drop for LocalBuffer {
    fn drop(&mut self) {
        // SAFETY: the handles are owned here (a null memory is ignored); callers wait for
        // their submissions before dropping a buffer.
        unsafe {
            self.context.device.destroy_buffer(self.buffer, None);
            self.context.device.free_memory(self.memory, None);
        }
    }
}
