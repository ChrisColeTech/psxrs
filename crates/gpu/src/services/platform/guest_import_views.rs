//! A guest section's view in this process, for `guest_imports.rs` to import pieces of.

use os::sections::GuestSection;

/// Maps `section` anywhere in this process from `handle` (closed here), answers its address.
#[cfg(windows)]
pub(in crate::services::platform) fn map_view(
    handle: u64,
    section: &GuestSection,
) -> Result<usize, String> {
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
pub(in crate::services::platform) fn map_view(
    handle: u64,
    _section: &GuestSection,
) -> Result<usize, String> {
    Ok(handle as usize)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(in crate::services::platform) fn map_view(
    _handle: u64,
    _section: &GuestSection,
) -> Result<usize, String> {
    Err("guest sections are mapped on Windows only".into())
}

/// Unmaps a view `map_view` made, once no import is left in it.
#[cfg(windows)]
pub(in crate::services::platform) fn unmap_view(address: usize) {
    use windows_sys::Win32::System::Memory::{MEMORY_MAPPED_VIEW_ADDRESS, UnmapViewOfFile};
    // SAFETY: a view this process mapped, unmapped once, after its imports were freed.
    unsafe {
        UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
            Value: address as _,
        })
    };
}

#[cfg(not(windows))]
pub(in crate::services::platform) fn unmap_view(_address: usize) {}
