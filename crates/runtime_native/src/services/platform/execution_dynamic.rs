use std::ffi::c_void;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_READONLY,
    PAGE_READWRITE, VirtualAlloc, VirtualFree,
};

use super::execution::{count, decrement, increment};
use super::memory::last_error;
use crate::RuntimeError;

const GUEST_MAP_START: u64 = 0x10_0000_0000;
static MAPPINGS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone)]
pub(crate) struct DynamicMappings(Arc<Mutex<State>>);

struct State {
    next: u64,
    mappings: Vec<Mapping>,
}

struct Mapping(*mut c_void);

// SAFETY: Mapping only owns an address released under the enclosing mutex; no pointee is accessed.
unsafe impl Send for Mapping {}

impl DynamicMappings {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(State {
            next: GUEST_MAP_START,
            mappings: Vec::new(),
        })))
    }

    pub(crate) fn map(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
        alignment: u64,
    ) -> Result<u64, RuntimeError> {
        let alignment = alignment.max(0x1_0000);
        if size == 0 || !alignment.is_power_of_two() {
            return Err(RuntimeError::new(
                "guest mapping",
                "arguments",
                "invalid size or alignment",
            ));
        }
        let mut state = self
            .0
            .lock()
            .map_err(|_| RuntimeError::new("guest mapping", "state", "lock poisoned"))?;
        let address = if hint == 0 {
            align(state.next, alignment)?
        } else if hint & (alignment - 1) == 0 {
            hint
        } else {
            return Err(RuntimeError::new(
                "guest mapping",
                format!("{hint:#x}"),
                "unaligned hint",
            ));
        };
        let bytes = usize::try_from(size)
            .map_err(|_| RuntimeError::new("guest mapping", "size", "does not fit host"))?;
        // SAFETY: requests a private committed mapping at the checked identity address.
        let pointer = unsafe {
            VirtualAlloc(
                address as *const c_void,
                bytes,
                MEM_RESERVE | MEM_COMMIT,
                page_protection(protection),
            )
        };
        if pointer as u64 != address {
            if !pointer.is_null() {
                // SAFETY: releases the unexpected allocation returned above.
                unsafe { VirtualFree(pointer, 0, MEM_RELEASE) };
            }
            return Err(last_error("guest mapping", "identity allocation failed").into());
        }
        state.next = address
            .checked_add(size)
            .ok_or_else(|| RuntimeError::new("guest mapping", "end", "overflow"))?;
        state.mappings.push(Mapping(pointer));
        increment(&MAPPINGS);
        Ok(address)
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns the complete VirtualAlloc reservation.
        if unsafe { VirtualFree(self.0, 0, MEM_RELEASE) } != 0 {
            decrement(&MAPPINGS);
        }
    }
}

pub(crate) fn mapping_count() -> usize {
    count(&MAPPINGS)
}

fn align(value: u64, alignment: u64) -> Result<u64, RuntimeError> {
    value
        .checked_add(alignment - 1)
        .map(|last| last & !(alignment - 1))
        .ok_or_else(|| RuntimeError::new("guest mapping", "alignment", "overflow"))
}

fn page_protection(protection: u32) -> u32 {
    match (protection & 4 != 0, protection & 2 != 0) {
        (true, true) => PAGE_EXECUTE_READWRITE,
        (true, false) => PAGE_EXECUTE_READ,
        (false, true) => PAGE_READWRITE,
        (false, false) => PAGE_READONLY,
    }
}
