//! The mirror's placeholder mechanics (`guest_view.rs`): its two placeholders (the guest window
//! and the AMM window), a hole in one for a logged view, the runner's section mapped into it,
//! and the view taken out again.

use windows_sys::Win32::Foundation::{CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows_sys::Win32::System::Memory::{
    MEM_PRESERVE_PLACEHOLDER, MEM_RELEASE, MEM_REPLACE_PLACEHOLDER, MEM_RESERVE,
    MEM_RESERVE_PLACEHOLDER, MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile3,
    PAGE_NOACCESS, PAGE_READWRITE, UnmapViewOfFile2, VirtualAlloc2, VirtualFree, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::GuestView;
use crate::constants::guest::WINDOW_SIZE;
use crate::services::platform::LoggedView;
use os::mapper::{AMM_BASE, in_amm_window};

/// winnt.h's `MEM_COALESCE_PLACEHOLDERS`, which windows-sys doesn't name.
const MEM_COALESCE_PLACEHOLDERS: u32 = 0x1;

/// A placeholder reservation of `size` bytes in this process, released with `release`.
pub(super) fn placeholder(size: u64) -> Result<usize, String> {
    let kind = MEM_RESERVE | MEM_RESERVE_PLACEHOLDER;
    let (none, no_parameters) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: a placeholder reservation of this process, released in the mirror's `drop`.
    let base = unsafe {
        VirtualAlloc2(
            none,
            none,
            size as usize,
            kind,
            PAGE_NOACCESS,
            no_parameters,
            0,
        )
    } as usize;
    match base {
        0 => Err(format!(
            "VirtualAlloc2 placeholder: {}",
            std::io::Error::last_os_error()
        )),
        base => Ok(base),
    }
}

/// Releases every placeholder piece of `[base, base + size)` once its views are gone. A mapped
/// view splits the reservation, and releasing the base alone kept the rest reserved: with a 1
/// TiB window, a process that opens many mirrors (the round-trip tests) ran out of address space.
pub(super) fn release(base: usize, size: usize) {
    let (mut at, end) = (base, base + size);
    let length = size_of::<MEMORY_BASIC_INFORMATION>();
    while at < end {
        let mut info = std::mem::MaybeUninit::<MEMORY_BASIC_INFORMATION>::zeroed();
        // SAFETY: a query of this process's own placeholder into a local.
        if unsafe { VirtualQuery(at as _, info.as_mut_ptr(), length) } == 0 {
            return;
        }
        // SAFETY: filled by the successful query.
        let info = unsafe { info.assume_init() };
        if info.AllocationBase as usize == at {
            // SAFETY: a placeholder piece of this mirror, released once.
            unsafe { VirtualFree(at as _, 0, MEM_RELEASE) };
        }
        at = (info.BaseAddress as usize + info.RegionSize).max(at + 1);
    }
}

impl GuestView {
    /// This process's address of guest `[address, address + length)`, which must lie in one of
    /// the two windows.
    pub(super) fn host(&self, address: u64, length: u64) -> Option<usize> {
        let end = address.checked_add(length)?;
        if end <= WINDOW_SIZE {
            return Some(self.base + address as usize);
        }
        in_amm_window(address, length).then(|| self.amm + (address - AMM_BASE) as usize)
    }

    /// Makes `[at, at + size)` one placeholder piece of this window: split out of a larger one,
    /// or joined from the pieces that make it up exactly.
    fn hole(&self, at: usize, size: usize) -> bool {
        let mut info = std::mem::MaybeUninit::<MEMORY_BASIC_INFORMATION>::zeroed();
        let length = size_of::<MEMORY_BASIC_INFORMATION>();
        // SAFETY: a query of this process's own window into a local.
        if unsafe { VirtualQuery(at as _, info.as_mut_ptr(), length) } == 0 {
            return false;
        }
        // SAFETY: filled by the successful query.
        let info = unsafe { info.assume_init() };
        let end = info.BaseAddress as usize + info.RegionSize;
        if info.AllocationBase as usize == at && end == at + size {
            return true;
        }
        // SAFETY: placeholder ranges of this process's window; the system checks them.
        unsafe {
            VirtualFree(at as _, size, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER) != 0
                || VirtualFree(at as _, size, MEM_RELEASE | MEM_COALESCE_PLACEHOLDERS) != 0
        }
    }

    /// Maps the logged view's section at the same offset of this window.
    pub(super) fn map(&self, entry: &LoggedView) -> bool {
        let Some(at) = self.host(entry.address, entry.size) else {
            return false;
        };
        if !self.hole(at, entry.size as usize) {
            return false;
        }
        let mut section: HANDLE = std::ptr::null_mut();
        // SAFETY: the runner's handle value from its log, copied into this process. The runner
        // closes it only after this process has said it saw the view die.
        let copied = unsafe {
            let (me, source) = (GetCurrentProcess(), entry.handle as usize as HANDLE);
            let access = DUPLICATE_SAME_ACCESS;
            DuplicateHandle(self.runner, source, me, &mut section, 0, 0, access)
        };
        if copied == 0 {
            return false;
        }
        // SAFETY: the section over the placeholder piece made above; the copy of its handle is
        // closed at once (the view keeps the section).
        unsafe {
            let (me, none) = (GetCurrentProcess(), std::ptr::null_mut());
            let (size, kind, offset) = (entry.size as usize, MEM_REPLACE_PLACEHOLDER, entry.offset);
            let view = MapViewOfFile3(
                section,
                me,
                at as _,
                offset,
                size,
                kind,
                PAGE_READWRITE,
                none,
                0,
            );
            CloseHandle(section);
            !view.Value.is_null()
        }
    }

    /// Takes a view this mirror mapped out of the window, keeping its placeholder piece.
    pub(super) fn unmap(&self, entry: &LoggedView) {
        let Some(at) = self.host(entry.address, entry.size) else {
            return;
        };
        let view = MEMORY_MAPPED_VIEW_ADDRESS { Value: at as _ };
        // SAFETY: a view this mirror mapped.
        unsafe { UnmapViewOfFile2(GetCurrentProcess(), view, MEM_PRESERVE_PLACEHOLDER) };
    }
}
