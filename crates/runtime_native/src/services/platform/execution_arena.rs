use crate::RuntimeError;
use std::ffi::c_void;
use windows_sys::Win32::System::Memory::{
    MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, VirtualAlloc, VirtualFree,
};

/// An inaccessible address reservation, acquired before graphics device creation.
pub(crate) struct Arena {
    start: u64,
    size: u64,
}

impl Arena {
    pub(crate) fn new(start: u64, size: u64) -> Result<Self, RuntimeError> {
        let size = usize::try_from(size)
            .map_err(|e| RuntimeError::new("native arena", "size", e.to_string()))?;
        // SAFETY: reserves address space only; no guest/host data is accessed.
        let pointer =
            unsafe { VirtualAlloc(start as *const c_void, size, MEM_RESERVE, PAGE_NOACCESS) };
        if pointer as u64 != start {
            if !pointer.is_null() {
                // SAFETY: releases only the unexpected allocation made above.
                unsafe { VirtualFree(pointer, 0, MEM_RELEASE) };
            }
            return Err(RuntimeError::new(
                "native arena",
                format!("{start:#x}+{size:#x}"),
                "identity reservation failed before device creation",
            ));
        }
        Ok(Self {
            start,
            size: size as u64,
        })
    }
    pub(crate) fn contains(&self, start: u64, size: u64) -> bool {
        start >= self.start
            && start
                .checked_add(size)
                .is_some_and(|end| end <= self.start.saturating_add(self.size))
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        // SAFETY: this arena owns the reservation; committed submappings drop first.
        unsafe { VirtualFree(self.start as *mut c_void, 0, MEM_RELEASE) };
    }
}
