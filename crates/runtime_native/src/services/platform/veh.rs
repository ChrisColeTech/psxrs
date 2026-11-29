//! Vectored-handler lifecycle and synthetic illegal-instruction classification.

use super::memory::last_error;
use crate::{ProbeError, VehReport, classify_illegal_instruction};
use std::ffi::c_void;
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
    RemoveVectoredExceptionHandler,
};

unsafe extern "system" fn probe_handler(_information: *mut EXCEPTION_POINTERS) -> i32 {
    EXCEPTION_CONTINUE_SEARCH
}

struct Registration(*mut c_void);

impl Registration {
    fn remove(&mut self) -> bool {
        if self.0.is_null() {
            return true;
        }
        // SAFETY: this is the live handle returned by AddVectoredExceptionHandler.
        let removed = unsafe { RemoveVectoredExceptionHandler(self.0) } != 0;
        if removed {
            self.0 = std::ptr::null_mut();
        }
        removed
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = self.remove();
    }
}

pub fn probe() -> Result<VehReport, ProbeError> {
    // SAFETY: installs a handler that only returns CONTINUE_SEARCH and retains its handle for removal.
    let handle = unsafe { AddVectoredExceptionHandler(1, Some(probe_handler)) };
    if handle.is_null() {
        return Err(last_error(
            "VEH installation",
            "AddVectoredExceptionHandler returned null",
        ));
    }
    let mut registration = Registration(handle);
    let synthetic_class =
        classify_illegal_instruction(0xC000_001D, &[0x66, 0x0F, 0x78, 0xC1, 8, 4]);
    let removed = registration.remove();
    if !removed {
        return Err(last_error(
            "VEH removal",
            "RemoveVectoredExceptionHandler failed",
        ));
    }
    Ok(VehReport {
        installed: true,
        removed,
        synthetic_class,
    })
}
