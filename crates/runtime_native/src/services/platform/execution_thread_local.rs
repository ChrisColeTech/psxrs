use std::ffi::c_void;

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
};

use super::memory::last_error;
use crate::{RuntimeError, package::ThreadLocal};

pub(crate) struct ThreadLocalAllocation {
    pointer: *mut u8,
    tcb_offset: usize,
}

// SAFETY: the allocation is uniquely owned and is only dereferenced by the thread holding it.
unsafe impl Send for ThreadLocalAllocation {}

impl ThreadLocalAllocation {
    pub(crate) fn new(mut tls: ThreadLocal, preferred: Option<u64>) -> Result<Self, RuntimeError> {
        let dtv_offset = (tls.bytes.len() + 15) & !15;
        let size = dtv_offset + tls.dtv.len() * 8;
        let requested = preferred.unwrap_or(0) as *const c_void;
        // SAFETY: requests one private writable allocation for this thread's TLS, DTV, and TCB.
        let pointer =
            unsafe { VirtualAlloc(requested, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) }
                as *mut u8;
        if pointer.is_null() || preferred.is_some_and(|address| pointer as u64 != address) {
            if !pointer.is_null() {
                // SAFETY: releases the unexpected complete reservation.
                unsafe { VirtualFree(pointer.cast(), 0, MEM_RELEASE) };
            }
            return Err(last_error("guest TLS", "identity allocation failed").into());
        }
        // SAFETY: allocation is writable and all offsets were built from the bounded TLS model.
        unsafe {
            std::ptr::copy_nonoverlapping(tls.bytes.as_ptr(), pointer, tls.bytes.len());
            for (value, present) in tls.dtv.iter_mut().zip(&tls.dtv_present) {
                if *present {
                    *value += pointer as u64;
                }
            }
            std::ptr::copy_nonoverlapping(
                tls.dtv.as_ptr().cast::<u8>(),
                pointer.add(dtv_offset),
                tls.dtv.len() * 8,
            );
            let tcb = pointer.add(tls.tcb_offset);
            std::ptr::write(tcb.cast::<u64>(), tcb as u64);
            std::ptr::write(tcb.add(8).cast::<u64>(), pointer.add(dtv_offset) as u64);
            std::ptr::write(tcb.add(0x10).cast::<u64>(), tcb as u64);
            std::ptr::write(tcb.add(0x28).cast::<u64>(), 0x595e_9fbd_94fd_a766);
        }
        Ok(Self {
            pointer,
            tcb_offset: tls.tcb_offset,
        })
    }

    pub(crate) fn tcb(&self) -> *mut u8 {
        // SAFETY: tcb_offset was validated and remains within this live allocation.
        unsafe { self.pointer.add(self.tcb_offset) }
    }
}

impl Drop for ThreadLocalAllocation {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns the complete allocation.
        unsafe { VirtualFree(self.pointer.cast(), 0, MEM_RELEASE) };
    }
}
