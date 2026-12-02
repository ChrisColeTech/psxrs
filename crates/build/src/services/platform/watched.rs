//! For tests only: memory reserved with a write watch, as the runner reserves the guest's.

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc};

/// `MEM_WRITE_WATCH`, which windows-sys 0.52 doesn't name (winnt.h: 0x00200000).
const MEM_WRITE_WATCH: u32 = 0x20_0000;

/// `pages` committed read-write pages of a new reservation with a write watch; never freed.
pub(crate) fn watched_pages(pages: usize) -> u64 {
    let kind = MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH;
    let size = pages * crate::constants::guest::WATCH_PAGE as usize;
    // SAFETY: a new allocation at an address the system picks; the caller checks it.
    unsafe { VirtualAlloc(std::ptr::null(), size, kind, PAGE_READWRITE) as u64 }
}
