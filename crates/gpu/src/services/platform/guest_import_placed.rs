//! One view of each guest section for the whole process (docs/waves/FLWIN-STALL.md item 1):
//! the draws' spans (`host_spans.rs`) and the lane path's pieces (`wave_memory.rs`) each
//! mapped their own view of a section, so a cell imported for one was imported again for the
//! other (`render::shared` keys an import by its host pointer). Here a section is mapped once,
//! at its guest address in one window (`guest_import_views.rs`), and asked again it is the same
//! view. A view is found again only for the same section object (`CompareObjectHandles` on the
//! handle kept beside it), never by its address alone: two runners' sections at one address are
//! two views. A view is kept for the process's life, as the draws' always were.

use os::sections::GuestSection;

#[cfg(windows)]
use super::views::{Window, map_view};

/// One placed view: the section it is of, a handle to that section, and the view.
#[cfg(windows)]
struct Placed {
    section: GuestSection,
    handle: usize,
    view: usize,
}

#[cfg(windows)]
struct Views {
    window: Option<Window>,
    placed: Vec<Placed>,
}

/// The view of `section`, whose handle `open` gave (and which this closes): the one placed
/// before for the same section object, else a new one.
#[cfg(windows)]
pub(in crate::services::platform) fn placed_view(
    handle: u64,
    section: &GuestSection,
) -> Result<usize, String> {
    use std::sync::{Mutex, PoisonError};
    use windows_sys::Win32::Foundation::{
        CloseHandle, CompareObjectHandles, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    static VIEWS: Mutex<Option<Views>> = Mutex::new(None);
    let mut held = VIEWS.lock().unwrap_or_else(PoisonError::into_inner);
    let views = held.get_or_insert_with(|| Views {
        window: Window::reserve(),
        placed: Vec::new(),
    });
    let same = |placed: &&Placed| {
        // SAFETY: both are open handles of this process (the kept one is never closed).
        placed.section == *section
            && unsafe { CompareObjectHandles(placed.handle as HANDLE, handle as HANDLE) } != 0
    };
    if let Some(placed) = views.placed.iter().find(same) {
        // SAFETY: the caller's handle, closed once; the view keeps its section.
        unsafe { CloseHandle(handle as HANDLE) };
        return Ok(placed.view);
    }
    let mut kept: HANDLE = std::ptr::null_mut();
    // SAFETY: duplicates the caller's open handle within this process, into `kept`.
    let duplicated = unsafe {
        let me = GetCurrentProcess();
        let (source, target) = (handle as HANDLE, &raw mut kept);
        DuplicateHandle(me, source, me, target, 0, 0, DUPLICATE_SAME_ACCESS)
    };
    let view = map_view(handle, section, views.window.as_ref())?;
    if duplicated != 0 {
        let handle = kept as usize;
        let section = *section;
        views.placed.push(Placed {
            section,
            handle,
            view,
        });
    }
    Ok(view)
}

/// Elsewhere the section is already in this process (`map_view`): its view is its handle.
#[cfg(not(windows))]
pub(in crate::services::platform) fn placed_view(
    handle: u64,
    section: &GuestSection,
) -> Result<usize, String> {
    super::views::map_view(handle, section, None)
}
