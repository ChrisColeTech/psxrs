use std::sync::atomic::{AtomicUsize, Ordering};

use super::execution_fault::{Handler, fault_count};
use super::execution_mapping::{Mapping, mapping_count};
use super::execution_tls::{Slot, slot_count};
use crate::{LoadedPackage, RawDispatcher, RuntimeError};
use windows_sys::Win32::System::Threading::GetCurrentThreadStackLimits;

pub(crate) use super::execution_tls::ThreadBinding;

pub(crate) struct Session {
    _handler: Handler,
    _mappings: Vec<Mapping>,
    slot: Slot,
}

impl Session {
    pub(crate) fn new(package: &LoadedPackage, raw: &RawDispatcher) -> Result<Self, RuntimeError> {
        let handler = Handler::install(package, raw)?;
        let slot = Slot::new()?;
        let mut mappings = Vec::with_capacity(package.modules.len());
        for module in &package.modules {
            mappings.push(Mapping::new(module)?);
        }
        Ok(Self {
            _handler: handler,
            _mappings: mappings,
            slot,
        })
    }

    pub(crate) fn tls_slot(&self) -> u32 {
        self.slot.index()
    }

    pub(crate) fn call(&self, address: u64) -> Result<u64, RuntimeError> {
        call_guest(address)
    }
}

pub(crate) fn call_guest(address: u64) -> Result<u64, RuntimeError> {
    if address == 0 {
        return Err(RuntimeError::new("guest call", "0x0", "null target"));
    }
    type Guest = unsafe extern "sysv64" fn() -> u64;
    // SAFETY: runtime validation requires a mapped executable target with this synthetic signature.
    let function: Guest = unsafe { std::mem::transmute(address as usize) };
    // SAFETY: function points at the validated synthetic SysV guest entry.
    Ok(unsafe { function() })
}

pub(crate) fn verify_stack_limits(minimum: usize) -> Result<(), RuntimeError> {
    let mut low = 0usize;
    let mut high = 0usize;
    // SAFETY: writes the current thread's TEB stack limits into valid outputs.
    unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
    if high <= low || high - low < minimum {
        return Err(RuntimeError::new(
            "guest thread stack",
            format!("{low:#x}..{high:#x}"),
            format!("smaller than requested {minimum:#x}"),
        ));
    }
    Ok(())
}

pub(crate) fn counters() -> (usize, usize, usize, usize) {
    (
        mapping_count(),
        Handler::count(),
        slot_count(),
        fault_count(),
    )
}

pub(crate) fn increment(counter: &AtomicUsize) {
    counter.fetch_add(1, Ordering::SeqCst);
}

pub(crate) fn decrement(counter: &AtomicUsize) {
    counter.fetch_sub(1, Ordering::SeqCst);
}

pub(crate) fn count(counter: &AtomicUsize) -> usize {
    counter.load(Ordering::SeqCst)
}
