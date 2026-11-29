//! Synthetic guest TCB held in one Windows TLS slot.

use super::memory::last_error;
use crate::constants::{TLS_EXPECTED_VALUE, TLS_FIELD_INDEX};
use crate::{ProbeError, TlsReport};
use std::ffi::c_void;
use windows_sys::Win32::System::Threading::{
    TLS_OUT_OF_INDEXES, TlsAlloc, TlsFree, TlsGetValue, TlsSetValue,
};

struct Slot(u32);

impl Drop for Slot {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns the allocated TLS index.
        unsafe {
            TlsSetValue(self.0, std::ptr::null_mut());
            TlsFree(self.0);
        }
    }
}

fn trampoline(slot: u32, displacement: usize) -> Result<u64, ProbeError> {
    // SAFETY: reads the value associated with the live slot on this thread.
    let tcb = unsafe { TlsGetValue(slot) };
    if tcb.is_null() {
        return Err(last_error("TLS trampoline", "TlsGetValue returned null"));
    }
    // SAFETY: the probe installs a u64 array and displacement names one of its fields.
    Ok(unsafe { std::ptr::read(tcb.cast::<u8>().add(displacement).cast::<u64>()) })
}

pub fn probe() -> Result<TlsReport, ProbeError> {
    // SAFETY: allocates one process TLS index.
    let slot = unsafe { TlsAlloc() };
    if slot == TLS_OUT_OF_INDEXES {
        return Err(last_error(
            "TLS allocation",
            "TlsAlloc exhausted the index table",
        ));
    }
    let slot = Slot(slot);
    let mut tcb = Box::new([0u64; 8]);
    tcb[TLS_FIELD_INDEX] = TLS_EXPECTED_VALUE;
    // SAFETY: the box remains alive until after the slot is cleared by Slot::drop.
    if unsafe { TlsSetValue(slot.0, tcb.as_mut_ptr().cast::<c_void>()) } == 0 {
        return Err(last_error("TLS binding", "TlsSetValue failed"));
    }
    let field_offset = TLS_FIELD_INDEX * size_of::<u64>();
    let value = trampoline(slot.0, field_offset)?;
    Ok(TlsReport {
        slot: slot.0,
        tcb_address: tcb.as_ptr() as u64,
        field_offset,
        value,
        expected: TLS_EXPECTED_VALUE,
    })
}
