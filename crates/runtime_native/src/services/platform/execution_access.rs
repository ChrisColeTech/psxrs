//! Session-scoped identity memory for asynchronous graphics/vblank readers and writers.
use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use os::{GuestAccess, RegistryError};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::execution_dynamic::DynamicMappings;
use crate::constants::access::*;

struct State {
    ranges: Vec<(u64, u64)>,
    dynamic: DynamicMappings,
}

pub(crate) struct IdentityAccess(Mutex<Option<State>>);

/// Closing the lease waits for in-flight host accesses before mappings can be freed.
pub(crate) struct AccessLease(pub Arc<IdentityAccess>);

impl AccessLease {
    pub(crate) fn new(ranges: Vec<(u64, u64)>, dynamic: DynamicMappings) -> Self {
        Self(Arc::new(IdentityAccess(Mutex::new(Some(State {
            ranges,
            dynamic,
        })))))
    }

    pub(crate) fn close(&self) {
        if let Ok(mut state) = self.0.0.lock() {
            *state = None;
        }
    }
}

impl Drop for AccessLease {
    fn drop(&mut self) {
        self.close();
    }
}

impl IdentityAccess {
    fn transfer(
        &self,
        address: u64,
        bytes: *mut u8,
        size: usize,
        write: bool,
    ) -> Result<(), RegistryError> {
        let fail = |detail| RegistryError::new(MEMORY, format!("{address:#x}+{size:#x}"), detail);
        let state = self.0.lock().map_err(|_| fail(POISONED))?;
        let state = state.as_ref().ok_or_else(|| fail(CLOSED))?;
        let end = address
            .checked_add(size as u64)
            .ok_or_else(|| fail(OVERFLOW))?;
        if address == 0 {
            return Err(fail(UNMAPPED));
        }
        let mut ranges = state.ranges.clone();
        ranges.extend(
            state
                .dynamic
                .ranges()
                .map_err(|e| RegistryError::new(MEMORY, "ranges", e.to_string()))?,
        );
        ranges.sort_unstable();
        let mut covered = address;
        for (low, high) in ranges {
            if low <= covered && high > covered {
                covered = high;
            }
            if covered >= end {
                break;
            }
        }
        if covered < end {
            return Err(fail(UNMAPPED));
        }
        if size == 0 {
            return Ok(());
        }
        if !super::execution_protect::allows(address, size, write) {
            return Err(fail(ACCESS_DENIED));
        }
        let mut transferred = 0;
        // SAFETY: caller supplies a live buffer of size bytes. Process-memory APIs validate
        // page access and avoid Rust references to concurrently modified guest storage. The
        // lease mutex prevents session teardown until the complete transfer has returned.
        let success = unsafe {
            if write {
                WriteProcessMemory(
                    GetCurrentProcess(),
                    address as *const c_void,
                    bytes.cast(),
                    size,
                    &mut transferred,
                )
            } else {
                ReadProcessMemory(
                    GetCurrentProcess(),
                    address as *const c_void,
                    bytes.cast(),
                    size,
                    &mut transferred,
                )
            }
        };
        if success == 0 || transferred != size {
            return Err(fail(ACCESS_DENIED));
        }
        Ok(())
    }
}

impl GuestAccess for IdentityAccess {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.transfer(address, bytes.as_mut_ptr(), bytes.len(), false)
    }
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        // The process-memory write reads this buffer; it never mutates it.
        self.transfer(address, bytes.as_ptr().cast_mut(), bytes.len(), true)
    }
}
