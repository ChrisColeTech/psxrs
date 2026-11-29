use std::ffi::c_void;
use std::sync::atomic::AtomicUsize;

use windows_sys::Win32::System::Threading::{
    TLS_OUT_OF_INDEXES, TlsAlloc, TlsFree, TlsGetValue, TlsSetValue,
};

use super::execution::{count, decrement, increment};
use super::memory::last_error;
use crate::RuntimeError;

static TLS_SLOTS: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct Slot(u32);

impl Slot {
    pub(crate) fn new() -> Result<Self, RuntimeError> {
        // SAFETY: allocates one process TLS index owned by Self.
        let slot = unsafe { TlsAlloc() };
        if slot == TLS_OUT_OF_INDEXES {
            return Err(last_error("guest TLS", "slot allocation failed").into());
        }
        increment(&TLS_SLOTS);
        Ok(Self(slot))
    }

    pub(crate) fn index(&self) -> u32 {
        self.0
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        // SAFETY: uniquely owns the slot after all guest threads have joined.
        if unsafe { TlsFree(self.0) } != 0 {
            decrement(&TLS_SLOTS);
        }
    }
}

pub(crate) struct ThreadBinding(u32);

impl ThreadBinding {
    pub(crate) fn new(slot: u32, tcb: *mut c_void) -> Result<Self, RuntimeError> {
        // SAFETY: tcb stays stable until this same-thread binding is dropped.
        if unsafe { TlsSetValue(slot, tcb) } == 0 {
            return Err(last_error("guest TLS", "thread binding failed").into());
        }
        // SAFETY: reads the slot just set on this thread without dereferencing it.
        if unsafe { TlsGetValue(slot) } != tcb {
            return Err(RuntimeError::new(
                "guest TLS",
                slot.to_string(),
                "thread binding did not round trip",
            ));
        }
        Ok(Self(slot))
    }
}

impl Drop for ThreadBinding {
    fn drop(&mut self) {
        // SAFETY: clears this thread's slot before its TCB is dropped.
        unsafe { TlsSetValue(self.0, std::ptr::null_mut()) };
    }
}

pub(crate) fn slot_count() -> usize {
    count(&TLS_SLOTS)
}
