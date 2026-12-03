use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_DECOMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_READONLY, PAGE_READWRITE, VirtualAlloc, VirtualFree,
};

use super::execution::{count, decrement, increment};
use super::memory::last_error;
use crate::RuntimeError;

const GUEST_MAP_START: u64 = 0x10_0000_0000;
static MAPPINGS: AtomicUsize = AtomicUsize::new(0);

/// The guest's mappings, and the protection it asked for.
#[derive(Clone)]
pub(crate) struct DynamicMappings(Arc<Mutex<State>>, Arc<Protected>);

struct State {
    next: u64,
    mappings: Vec<Mapping>,
    arena: Option<super::execution_arena::Arena>,
}

#[derive(Default)]
pub(crate) struct Protected {
    pub(crate) asked: os::Protections,
    /// Set by the first protect call: before it, the host looks at no page it touches.
    pub(crate) any: AtomicBool,
}

/// A reservation and its size.
struct Mapping(*mut c_void, u64, bool);

// SAFETY: Mapping only owns an address released under the enclosing mutex; no pointee is accessed.
unsafe impl Send for Mapping {}

impl DynamicMappings {
    pub(crate) fn new() -> Self {
        let state = State {
            next: GUEST_MAP_START,
            mappings: Vec::new(),
            arena: None,
        };
        Self(Arc::new(Mutex::new(state)), Arc::default())
    }

    pub(crate) fn protected(&self) -> &Protected {
        &self.1
    }

    pub(crate) fn reserve(&self, size: u64) -> Result<(), RuntimeError> {
        let mut state = self
            .0
            .lock()
            .map_err(|e| RuntimeError::new("native arena", "state", e.to_string()))?;
        state.arena = Some(super::execution_arena::Arena::new(GUEST_MAP_START, size)?);
        Ok(())
    }

    /// The start and end of every mapping.
    pub(crate) fn ranges(&self) -> Result<Vec<(u64, u64)>, RuntimeError> {
        let state = self
            .0
            .lock()
            .map_err(|_| RuntimeError::new("guest mapping", "state", "lock poisoned"))?;
        let range = |mapping: &Mapping| (mapping.0 as u64, mapping.0 as u64 + mapping.1);
        Ok(state.mappings.iter().map(range).collect())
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
        let in_arena = state
            .arena
            .as_ref()
            .is_some_and(|arena| arena.contains(address, size));
        if state.mappings.iter().any(|mapping| {
            address < mapping.0 as u64 + mapping.1
                && address.saturating_add(size) > mapping.0 as u64
        }) {
            return Err(RuntimeError::new(
                "guest mapping",
                "range",
                "overlaps a live mapping",
            ));
        }
        // SAFETY: commits inside our reserved arena or claims a new fixed-address mapping.
        let pointer = unsafe {
            VirtualAlloc(
                address as *const c_void,
                bytes,
                if in_arena {
                    MEM_COMMIT
                } else {
                    MEM_RESERVE | MEM_COMMIT
                },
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
        state.mappings.push(Mapping(pointer, size, in_arena));
        increment(&MAPPINGS);
        self.1
            .asked
            .set(address, size, protection)
            .map_err(|error| RuntimeError::new("guest mapping", "record", error.to_string()))?;
        Ok(address)
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        let (size, kind) = if self.2 {
            (self.1 as usize, MEM_DECOMMIT)
        } else {
            (0, MEM_RELEASE)
        };
        // SAFETY: owns this committed submapping, or the complete independent reservation.
        if unsafe { VirtualFree(self.0, size, kind) } != 0 {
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
