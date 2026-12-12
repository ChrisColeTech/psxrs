use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

/// A host-visible buffer, mapped for its whole life.
pub(in crate::services::platform) struct HostBuffer {
    context: Arc<Context>,
    pub buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    pointer: *mut u8,
    pub size: u64,
    /// The memory type its memory was allocated from.
    pub memory_type: u32,
}

// SAFETY: the mapping belongs to this buffer alone and is only reached through `&mut self` or
// `&self` methods that copy; Vulkan handles are plain identifiers.
unsafe impl Send for HostBuffer {}

/// Coherent memory the CPU writes; it may be write-combined, which the CPU reads very slowly.
const WRITTEN: vk::MemoryPropertyFlags = vk::MemoryPropertyFlags::from_raw(
    vk::MemoryPropertyFlags::HOST_VISIBLE.as_raw()
        | vk::MemoryPropertyFlags::HOST_COHERENT.as_raw(),
);
/// Coherent memory behind the CPU's cache, for what the CPU reads.
const READ: vk::MemoryPropertyFlags = vk::MemoryPropertyFlags::from_raw(
    WRITTEN.as_raw() | vk::MemoryPropertyFlags::HOST_CACHED.as_raw(),
);

/// What memory for a buffer the CPU reads must have: cached memory, when a type in `bits`
/// has it.
fn for_reading(memory: &vk::PhysicalDeviceMemoryProperties, bits: u32) -> vk::MemoryPropertyFlags {
    let types = memory.memory_types_as_slice().iter().enumerate();
    let mut usable = types.filter(|(index, _)| bits & (1 << index) != 0);
    match usable.any(|(_, kind)| kind.property_flags.contains(READ)) {
        true => READ,
        false => WRITTEN,
    }
}

/// What memory a buffer the device uses heavily must have: device-local and written, when a
/// type in `bits` has both. A card without a host-visible window into its memory (and a
/// device whose memory is the host's, where the first written type is already device-local)
/// keeps `WRITTEN`'s choice.
fn near(memory: &vk::PhysicalDeviceMemoryProperties, bits: u32) -> vk::MemoryPropertyFlags {
    let local = WRITTEN | vk::MemoryPropertyFlags::DEVICE_LOCAL;
    let types = memory.memory_types_as_slice().iter().enumerate();
    let mut usable = types.filter(|(index, _)| bits & (1 << index) != 0);
    match usable.any(|(_, kind)| kind.property_flags.contains(local)) {
        true => local,
        false => WRITTEN,
    }
}

impl HostBuffer {
    /// A buffer the CPU fills.
    pub fn create(
        context: &Arc<Context>,
        size: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, Error> {
        Self::with(context, size, usage, |_| WRITTEN)
    }

    /// A buffer the CPU fills now and then and the device's programs use all the time: in the
    /// device's own memory when a type of it is host-visible (a card's resizable window), so
    /// the programs' atomics stay on the card; else as `create` makes one.
    pub fn device_near(
        context: &Arc<Context>,
        size: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, Error> {
        Self::with(context, size, usage, |bits| near(&context.memory, bits))
    }

    /// A buffer the device fills and the CPU reads.
    pub fn read_back(context: &Arc<Context>, size: u64) -> Result<Self, Error> {
        let usage = vk::BufferUsageFlags::TRANSFER_DST;
        Self::with(context, size, usage, |bits| {
            for_reading(&context.memory, bits)
        })
    }

    fn with(
        context: &Arc<Context>,
        size: u64,
        usage: vk::BufferUsageFlags,
        flags: impl FnOnce(u32) -> vk::MemoryPropertyFlags,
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
            pointer: std::ptr::null_mut(),
            size,
            memory_type: 0,
        };
        // SAFETY: the buffer was just created on this device.
        let requirements = unsafe { device.get_buffer_memory_requirements(buffer) };
        let flags = flags(requirements.memory_type_bits);
        created.memory_type = context.memory_type(requirements, flags)?;
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(created.memory_type);
        // SAFETY: the memory type was chosen from this buffer's requirements.
        created.memory = unsafe { device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("buffer memory allocation", error))?;
        // SAFETY: the memory satisfies the requirements; offset zero is aligned.
        unsafe { device.bind_buffer_memory(buffer, created.memory, 0) }
            .map_err(|error| vk_error("buffer memory binding", error))?;
        let map = vk::MemoryMapFlags::empty();
        // SAFETY: the memory is host-visible and bound; it stays mapped until Drop frees it.
        created.pointer = unsafe { device.map_memory(created.memory, 0, size, map) }
            .map_err(|error| vk_error("buffer memory mapping", error))?
            .cast();
        Ok(created)
    }

    /// The mapped bytes, for the CPU to fill.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: the mapping covers `size` bytes for the buffer's life and `&mut self` makes
        // this the only reference; the device reads it only inside a submitted command.
        unsafe { std::slice::from_raw_parts_mut(self.pointer, self.size as usize) }
    }

    pub fn bytes(&self) -> &[u8] {
        // SAFETY: as in `bytes_mut`; shared reads of memory the device is not writing.
        unsafe { std::slice::from_raw_parts(self.pointer, self.size as usize) }
    }
}

impl Drop for HostBuffer {
    fn drop(&mut self) {
        // SAFETY: the handles are owned here; freeing the memory unmaps it; callers wait for
        // their submissions before dropping a buffer.
        unsafe {
            self.context.device.destroy_buffer(self.buffer, None);
            self.context.device.free_memory(self.memory, None);
        }
    }
}

#[cfg(test)]
#[path = "tests/buffer.rs"]
mod tests;
