//! The system and Vulkan calls behind `guest_imports.rs`: a guest section's view in this
//! process, a piece of it imported (`VK_EXT_external_memory_host`) as a buffer read by address,
//! and a spare dword any lane may load. Proven on the RTX 5090 (docs/waves/RDNA.md batch 12): a
//! pagefile section's view imports at 4 KiB alignment, and the device sees the runner's writes.

use ash::vk;

use super::context::{Context, vk_error};
use crate::model::Error;

/// A buffer the device reads by address, its memory, and the host bytes it imported (none for
/// a `spare`).
pub(super) struct Piece {
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
    pub address: u64,
    pub imported: u64,
}

impl Piece {
    pub fn free(&self, context: &Context) {
        // SAFETY: made on this device by `import` or `spare`; no submitted work uses it, as
        // every dispatch is waited for before its pieces change.
        unsafe {
            context.device.destroy_buffer(self.buffer, None);
            context.device.free_memory(self.memory, None);
        }
        if self.imported != 0 {
            crate::services::host_imports::freed(self.imported);
        }
    }
}

#[path = "guest_import_views.rs"]
mod views;
// The draw tests' copy of this file maps views but never unmaps one.
#[allow(unused_imports)]
pub(super) use views::{Window, map_view, unmap_view};
#[path = "guest_import_placed.rs"]
mod placed;
#[allow(unused_imports)]
pub(super) use placed::placed_view;

fn bound(
    context: &Context,
    info: vk::BufferCreateInfo<'_>,
    memory: impl FnOnce(vk::MemoryRequirements) -> Result<vk::DeviceMemory, Error>,
) -> Result<Piece, Error> {
    let device = &context.device;
    // SAFETY: a valid create info for this device.
    let buffer =
        unsafe { device.create_buffer(&info, None) }.map_err(|e| vk_error("buffer creation", e))?;
    // SAFETY: the buffer was made on this device.
    let requirements = unsafe { device.get_buffer_memory_requirements(buffer) };
    let memory = match memory(requirements) {
        Ok(memory) => memory,
        Err(error) => {
            // SAFETY: made above, used by nothing.
            unsafe { device.destroy_buffer(buffer, None) };
            return Err(error);
        }
    };
    let piece = Piece {
        buffer,
        memory,
        address: 0,
        imported: 0,
    };
    // SAFETY: the memory satisfies the buffer's requirements, and neither is bound yet.
    if let Err(error) = unsafe { device.bind_buffer_memory(buffer, memory, 0) } {
        piece.free(context);
        return Err(vk_error("buffer binding", error));
    }
    let info = vk::BufferDeviceAddressInfo::default().buffer(buffer);
    // SAFETY: the buffer is bound and has `SHADER_DEVICE_ADDRESS`; the device has the feature.
    let address = unsafe { device.get_buffer_device_address(&info) };
    Ok(Piece { address, ..piece })
}

/// Used by shaders, by address, and written by the queue's commands (labels, `wave_batch.rs`).
const USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
        | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS.as_raw()
        | vk::BufferUsageFlags::TRANSFER_DST.as_raw(),
);

#[path = "guest_import_watch.rs"]
mod watched;
pub(super) use watched::import;
/// Imports this process's memory now (`import` runs it as the write watch allows).
fn import_now(
    context: &Context,
    host: &ash::ext::external_memory_host::Device,
    pointer: usize,
    bytes: u64,
) -> Result<Piece, Error> {
    let kind = vk::ExternalMemoryHandleTypeFlags::HOST_ALLOCATION_EXT;
    let mut found = vk::MemoryHostPointerPropertiesEXT::default();
    // SAFETY: the pointer is mapped memory of this process; the structure lives through it.
    let result = unsafe {
        let device = context.device.handle();
        (host.fp().get_memory_host_pointer_properties_ext)(
            device,
            kind,
            pointer as *const _,
            &mut found,
        )
    };
    if result != vk::Result::SUCCESS {
        return Err(vk_error("host pointer properties", result));
    }
    let mut external = vk::ExternalMemoryBufferCreateInfo::default().handle_types(kind);
    let info = vk::BufferCreateInfo::default()
        .size(bytes)
        .usage(USAGE)
        .push_next(&mut external);
    let piece = bound(context, info, |mut requirements| {
        requirements.memory_type_bits &= found.memory_type_bits;
        let memory_type =
            context.memory_type(requirements, vk::MemoryPropertyFlags::HOST_VISIBLE)?;
        let mut imported = vk::ImportMemoryHostPointerInfoEXT::default()
            .handle_type(kind)
            .host_pointer(pointer as *mut _);
        let mut flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let allocate = vk::MemoryAllocateInfo::default()
            .allocation_size(bytes)
            .memory_type_index(memory_type)
            .push_next(&mut imported)
            .push_next(&mut flags);
        // SAFETY: the pointer and size meet the import's alignment and stay mapped while the
        // memory lives (`guest_imports.rs` frees it before unmapping).
        unsafe { context.device.allocate_memory(&allocate, None) }
            .map_err(|e| vk_error("host memory import", e))
    })?;
    crate::services::host_imports::made(bytes);
    Ok(Piece {
        imported: bytes,
        ..piece
    })
}

/// A small buffer of the device's own, read by address.
pub(super) fn spare(context: &Context) -> Result<Piece, Error> {
    let info = vk::BufferCreateInfo::default().size(256).usage(USAGE);
    bound(context, info, |requirements| {
        let memory_type = context.memory_type(requirements, vk::MemoryPropertyFlags::empty())?;
        let mut flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let allocate = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(memory_type)
            .push_next(&mut flags);
        // SAFETY: a plain allocation on this device.
        unsafe { context.device.allocate_memory(&allocate, None) }
            .map_err(|e| vk_error("spare allocation", e))
    })
}
