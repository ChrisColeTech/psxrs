//! Executable memory used only by generated synthetic probe code.

use crate::ProbeError;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_READWRITE, VirtualAlloc,
    VirtualFree, VirtualProtect,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

pub struct Executable {
    address: *mut c_void,
}

impl Executable {
    pub fn new(code: &[u8]) -> Result<Self, ProbeError> {
        // SAFETY: requests a private page-sized allocation from Windows.
        let address = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                code.len(),
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            )
        };
        if address.is_null() {
            return Err(last_error(
                "executable allocation",
                "VirtualAlloc returned null",
            ));
        }
        // SAFETY: the allocation is writable and at least code.len() bytes long.
        unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), address.cast(), code.len()) };
        let mut previous = 0;
        // SAFETY: changes protection on the allocation just created.
        let protected =
            unsafe { VirtualProtect(address, code.len(), PAGE_EXECUTE_READ, &mut previous) } != 0;
        if !protected {
            // SAFETY: releases the allocation after protection failed.
            unsafe { VirtualFree(address, 0, MEM_RELEASE) };
            return Err(last_error("executable protection", "VirtualProtect failed"));
        }
        // SAFETY: publishes the copied instructions to this process's instruction cache.
        let flushed =
            unsafe { FlushInstructionCache(GetCurrentProcess(), address, code.len()) } != 0;
        if !flushed {
            // SAFETY: releases the allocation after cache flush failed.
            unsafe { VirtualFree(address, 0, MEM_RELEASE) };
            return Err(last_error(
                "instruction cache flush",
                "FlushInstructionCache failed",
            ));
        }
        Ok(Self { address })
    }

    pub fn address(&self) -> u64 {
        self.address as u64
    }

    pub fn pointer(&self) -> *const c_void {
        self.address
    }
}

impl Drop for Executable {
    fn drop(&mut self) {
        // SAFETY: this is the base of this object's live VirtualAlloc allocation.
        unsafe { VirtualFree(self.address, 0, MEM_RELEASE) };
    }
}

pub fn last_error(operation: &'static str, detail: &str) -> ProbeError {
    // SAFETY: reads the calling thread's last-error value.
    let error = unsafe { GetLastError() };
    ProbeError {
        operation,
        os_error: Some(error),
        detail: detail.to_owned(),
    }
}
