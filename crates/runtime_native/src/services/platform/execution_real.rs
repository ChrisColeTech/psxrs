use std::ffi::c_void;

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
};

use super::execution::{Session, ThreadBinding, call_guest_args, verify_stack_limits};
use super::memory::last_error;
use crate::{LoadedPackage, RawDispatcher, RuntimeError};

const THREAD_LOCAL_BASE: u64 = 0x700_0000_0000;

pub(crate) fn run_thread(
    package: LoadedPackage,
    raw: RawDispatcher,
    registry: os::Registry,
    stack_size: usize,
    startup_boundary: bool,
) -> Result<(u64, Vec<String>), RuntimeError> {
    let tls = ThreadLocalAllocation::new(package.thread_local()?)?;
    let tcb = tls.tcb();
    let session = Session::new(
        &package,
        &raw,
        &registry,
        Some(tcb as u64),
        startup_boundary,
    )?;
    let _binding = ThreadBinding::new(session.tls_slot(), tcb.cast())?;
    verify_stack_limits(stack_size)?;
    let mut trace = vec!["backend:native".to_owned(), "main-thread:ready".to_owned()];
    for address in &package.manifest.runtime.initializers {
        call_guest_args(*address, [0; 6])?;
        trace.push(format!("init:{address:#x}"));
    }
    let name = b"eboot.bin\0";
    let mut params = [0u64; 4];
    params[0] = 1;
    params[1] = name.as_ptr() as u64;
    let address = params.as_ptr() as u64;
    trace.push(format!("entry:{:#x}", package.manifest.runtime.main));
    let status = call_guest_args(
        package.manifest.runtime.main,
        [address, guest_exit as *const () as u64, 0, 0, 0, 0],
    )?;
    if startup_boundary && !session.boundary_hit() {
        return Err(RuntimeError::new(
            "startup boundary",
            "main",
            "entry returned without hitting stop hook",
        ));
    }
    if startup_boundary && let Some(boundary) = &package.manifest.runtime.boundary {
        trace.push(format!(
            "boundary:{}:{:#x}:callsite={:#x}",
            boundary.name, boundary.address, boundary.callsite
        ));
    }
    Ok((status, trace))
}

struct ThreadLocalAllocation {
    pointer: *mut u8,
    tcb_offset: usize,
}

impl ThreadLocalAllocation {
    fn new(mut tls: crate::package::ThreadLocal) -> Result<Self, RuntimeError> {
        let dtv_offset = (tls.bytes.len() + 15) & !15;
        let size = dtv_offset + tls.dtv.len() * 8;
        // SAFETY: requests one deterministic private TLS/TCB mapping for the joined main thread.
        let pointer = unsafe {
            VirtualAlloc(
                THREAD_LOCAL_BASE as *const c_void,
                size,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            )
        } as *mut u8;
        if pointer as u64 != THREAD_LOCAL_BASE {
            if !pointer.is_null() {
                // SAFETY: releases the unexpected complete reservation.
                unsafe { VirtualFree(pointer.cast(), 0, MEM_RELEASE) };
            }
            return Err(last_error("main TLS", "identity allocation failed").into());
        }
        // SAFETY: the mapping is writable for size bytes and the source vectors are disjoint.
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

    fn tcb(&self) -> *mut u8 {
        // SAFETY: tcb_offset was used within this live allocation during construction.
        unsafe { self.pointer.add(self.tcb_offset) }
    }
}

impl Drop for ThreadLocalAllocation {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns the complete mapping.
        unsafe { VirtualFree(self.pointer.cast(), 0, MEM_RELEASE) };
    }
}

extern "sysv64" fn guest_exit(status: u64) -> u64 {
    status
}
