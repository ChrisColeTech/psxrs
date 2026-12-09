//! The system and Vulkan calls behind `guest_imports.rs`: a view of a guest section mapped in
//! this process, a piece of it imported (`VK_EXT_external_memory_host`) as a buffer read by
//! address, and a spare dword any lane may load. Proven on the RTX 5090 before use
//! (docs/waves/RDNA.md batch 12): a pagefile section's view imports at 4 KiB alignment, and
//! the device sees writes made through the runner's view of the same section.

use ash::vk;
use os::sections::GuestSection;

use super::context::{Context, vk_error};
use crate::model::Error;

/// A buffer the device reads by address, and its memory.
pub(super) struct Piece {
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
    pub address: u64,
}

impl Piece {
    pub fn free(&self, context: &Context) {
        // SAFETY: made on this device by `import` or `spare`; no submitted work uses it, as
        // every dispatch is waited for before its pieces change.
        unsafe {
            context.device.destroy_buffer(self.buffer, None);
            context.device.free_memory(self.memory, None);
        }
    }
}

/// Maps `section` anywhere in this process from `handle` (closed here), answers its address.
#[cfg(windows)]
pub(super) fn map_view(handle: u64, section: &GuestSection) -> Result<usize, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Memory::{MapViewOfFile3, PAGE_READWRITE};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let size = usize::try_from(section.size).map_err(|error| error.to_string())?;
    let (none, no_parameters) = (std::ptr::null(), std::ptr::null_mut());
    // SAFETY: a copy of the section's handle in this process, which the view keeps alive; the
    // handle is closed once, here.
    let view = unsafe {
        let handle = handle as usize as HANDLE;
        let me = GetCurrentProcess();
        let view = MapViewOfFile3(
            handle,
            me,
            none,
            section.offset,
            size,
            0,
            PAGE_READWRITE,
            no_parameters,
            0,
        );
        CloseHandle(handle);
        view
    };
    match view.Value as usize {
        0 => Err(format!(
            "MapViewOfFile3: {}",
            std::io::Error::last_os_error()
        )),
        address => Ok(address),
    }
}

/// The section is already in this process's address space (the single-process runner's window):
/// `handle` is the in-process base `GuestSections::open` returned, so the view is that pointer.
#[cfg(target_os = "macos")]
pub(super) fn map_view(handle: u64, _section: &GuestSection) -> Result<usize, String> {
    Ok(handle as usize)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(super) fn map_view(_handle: u64, _section: &GuestSection) -> Result<usize, String> {
    Err("guest sections are mapped on Windows only".into())
}

/// Unmaps a view `map_view` made, once no import is left in it.
#[cfg(windows)]
pub(super) fn unmap_view(address: usize) {
    use windows_sys::Win32::System::Memory::{MEMORY_MAPPED_VIEW_ADDRESS, UnmapViewOfFile};
    // SAFETY: a view this process mapped, unmapped once, after its imports were freed.
    unsafe {
        UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
            Value: address as _,
        })
    };
}

#[cfg(not(windows))]
pub(super) fn unmap_view(_address: usize) {}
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

/// Imports `bytes` of this process's memory at `pointer` (4 KiB aligned, mapped for as long
/// as the piece lives).
pub(super) fn import(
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
    bound(context, info, |mut requirements| {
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
