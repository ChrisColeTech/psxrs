//! A guest section's view in this process, for `guest_imports.rs` to import pieces of.
//!
//! A `Window` reserves the guest's whole address span here once, and a view mapped with one
//! is placed at its section's guest address inside it. Two sections that are neighbours in the
//! guest are then neighbours in this process, so a range that crosses from one into the next
//! (a V# over a pool the title mapped in two calls: First Light, docs/waves/FLWIN.md A1) is
//! one run of host memory and one import.

use os::sections::GuestSection;

/// The reserved span: any guest address the lifted code accepts is below it (8.5 TiB on the
/// PS5, `LX_GUEST_BOUND`). A section past it is mapped anywhere.
#[cfg(windows)]
const WINDOW_BYTES: u64 = 1 << 44;

/// Where guest address 0 is in this process's reservation.
pub(in crate::services::platform) struct Window(#[cfg_attr(not(windows), allow(dead_code))] usize);

impl Window {
    /// The reservation, or `None` when the system gives none (views are then mapped anywhere,
    /// and a range must be inside one section).
    #[cfg(windows)]
    pub fn reserve() -> Option<Self> {
        use windows_sys::Win32::System::Memory::{
            MEM_RESERVE, MEM_RESERVE_PLACEHOLDER, PAGE_NOACCESS, VirtualAlloc2,
        };
        let (anywhere, no_parameters) = (std::ptr::null(), std::ptr::null_mut());
        let kind = MEM_RESERVE | MEM_RESERVE_PLACEHOLDER;
        // SAFETY: reserves address space only, in this process; nothing is committed, and the
        // reservation is kept for the process's life.
        let base = unsafe {
            let me = std::ptr::null_mut();
            let bytes = WINDOW_BYTES as usize;
            VirtualAlloc2(me, anywhere, bytes, kind, PAGE_NOACCESS, no_parameters, 0)
        };
        (!base.is_null()).then_some(Self(base as usize))
    }

    // Only the Windows placed views reserve a window (`guest_import_placed.rs`).
    #[cfg(not(windows))]
    #[allow(dead_code)]
    pub fn reserve() -> Option<Self> {
        None
    }

    /// Where `section` goes in the reservation, when all of it is inside.
    #[cfg(windows)]
    fn place(&self, section: &GuestSection) -> Option<usize> {
        let end = section.address.checked_add(section.size)?;
        let offset = usize::try_from(section.address).ok()?;
        (end <= WINDOW_BYTES).then_some(self.0 + offset)
    }
}

/// Maps `section` from `handle` (closed here) and answers its address: at its guest address
/// in `window`, or anywhere without one or when its place there is taken.
#[cfg(windows)]
pub(in crate::services::platform) fn map_view(
    handle: u64,
    section: &GuestSection,
    window: Option<&Window>,
) -> Result<usize, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Memory::{
        MEM_PRESERVE_PLACEHOLDER, MEM_RELEASE, MEM_REPLACE_PLACEHOLDER, MapViewOfFile3,
        PAGE_READWRITE, VirtualFree,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let size = usize::try_from(section.size).map_err(|error| error.to_string())?;
    let handle = handle as usize as HANDLE;
    let map = |at: usize, kind: u32| {
        let no_parameters = std::ptr::null_mut();
        // SAFETY: a copy of the section's handle in this process, which the view keeps
        // alive; `at` is null or a placeholder of exactly `size` bytes cut below.
        let view = unsafe {
            let (me, at) = (GetCurrentProcess(), at as *const _);
            let offset = section.offset;
            MapViewOfFile3(
                handle,
                me,
                at,
                offset,
                size,
                kind,
                PAGE_READWRITE,
                no_parameters,
                0,
            )
        };
        view.Value as usize
    };
    let placed = window.and_then(|window| window.place(section)).map(|at| {
        // SAFETY: inside this process's own reservation: cuts a placeholder of the view's
        // size out of it (it fails, harmlessly, when a view is there or the cut exists).
        unsafe { VirtualFree(at as *mut _, size, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER) };
        map(at, MEM_REPLACE_PLACEHOLDER)
    });
    let view = match placed {
        Some(view) if view != 0 => view,
        _ => map(0, 0),
    };
    let failed = std::io::Error::last_os_error();
    // SAFETY: the handle is this call's to close, once; a view made keeps its section.
    unsafe { CloseHandle(handle) };
    match view {
        0 => Err(format!("MapViewOfFile3: {failed}")),
        address => Ok(address),
    }
}

/// The section is already in this process's address space (the single-process runner's window):
/// `handle` is the in-process base `GuestSections::open` returned, so the view is that pointer.
#[cfg(target_os = "macos")]
pub(in crate::services::platform) fn map_view(
    handle: u64,
    _section: &GuestSection,
    _window: Option<&Window>,
) -> Result<usize, String> {
    Ok(handle as usize)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(in crate::services::platform) fn map_view(
    _handle: u64,
    _section: &GuestSection,
    _window: Option<&Window>,
) -> Result<usize, String> {
    Err("guest sections are mapped on Windows only".into())
}

/// Unmaps a view `map_view` made anywhere, once no import is left in it.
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
