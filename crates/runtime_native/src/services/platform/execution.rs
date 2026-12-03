use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::execution_active::HandlerConfig;
use super::execution_dynamic::DynamicMappings;
use super::execution_fault::{Handler, fault_count};
use super::execution_guest_calls::GuestCalls;
use super::execution_imports::ImportTargets;
use super::execution_mapping::{Mapping, mapping_count};
use super::execution_tls::{Slot, slot_count};
use crate::{LoadedPackage, RawDispatcher, RuntimeError};
use windows_sys::Win32::System::Threading::GetCurrentThreadStackLimits;

pub(crate) use super::execution_tls::ThreadBinding;

pub(crate) struct Session {
    guest_calls: GuestCalls,
    registry: os::Registry,
    _handler: Handler,
    access: super::execution_access::AccessLease,
    _mappings: Vec<Mapping>,
    _imports: ImportTargets,
    _dynamic: DynamicMappings,
    boundary_hit: Arc<std::sync::atomic::AtomicBool>,
    slot: Slot,
}

impl Session {
    pub(crate) fn new(
        package: &LoadedPackage,
        raw: &RawDispatcher,
        registry: &os::Registry,
        tcb: Option<u64>,
        startup_boundary: bool,
    ) -> Result<Self, RuntimeError> {
        Self::with_graphics(package, raw, registry, tcb, startup_boundary, None)
    }

    pub(crate) fn with_graphics(
        package: &LoadedPackage,
        raw: &RawDispatcher,
        registry: &os::Registry,
        tcb: Option<u64>,
        startup_boundary: bool,
        graphics: Option<&crate::graphics::GraphicsSetup>,
    ) -> Result<Self, RuntimeError> {
        let imports = ImportTargets::new(&package.manifest.imports)?;
        let dynamic = DynamicMappings::new();
        let slot = Slot::new()?;
        let boundary_hit = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let boundary = startup_boundary
            .then_some(package.manifest.runtime.boundary.as_ref())
            .flatten()
            .map(|value| value.callsite);
        let mut bound = package.clone();
        bound.bind_imports(|import| imports.target(import))?;
        if let Some(tcb) = tcb {
            bound.set_tls_base(tcb)?;
        }
        if let Some(boundary) = boundary {
            bound.install_boundary(boundary)?;
        }
        let mut mappings = Vec::with_capacity(bound.modules.len());
        for module in &bound.modules {
            mappings.push(Mapping::new(module)?);
        }
        let (registry, access) =
            super::execution_graphics::prepare(package, registry, dynamic.clone(), graphics)?;
        let guest_calls = GuestCalls::new(package.thread_local()?, slot.index(), registry.clone());
        let config = HandlerConfig::new(
            registry.clone(),
            imports.sites.clone(),
            dynamic.clone(),
            guest_calls.clone(),
            boundary,
            boundary_hit.clone(),
            super::execution_stop::main_thread(),
        );
        let handler = Handler::install(package, raw, config)?;
        Ok(Self {
            guest_calls,
            registry: registry.clone(),
            _handler: handler,
            access,
            _mappings: mappings,
            _imports: imports,
            _dynamic: dynamic,
            boundary_hit,
            slot,
        })
    }

    pub(crate) fn tls_slot(&self) -> u32 {
        self.slot.index()
    }

    pub(crate) fn boundary_hit(&self) -> bool {
        self.boundary_hit.load(Ordering::SeqCst)
    }

    pub(crate) fn call(&self, address: u64) -> Result<u64, RuntimeError> {
        call_guest(address)
    }

    pub(crate) fn bind_current(&self, handle: u64, thread_pointer: u64) {
        self.guest_calls.bind_current(handle, thread_pointer);
    }

    pub(crate) fn finish_current(&self) -> Result<(), RuntimeError> {
        self.guest_calls.finish()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.guest_calls.begin_stop();
        self.registry.stop_lifecycle();
        self.guest_calls.shutdown();
        self.access.close();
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

pub(crate) fn call_guest_args(address: u64, args: [u64; 6]) -> Result<u64, RuntimeError> {
    if address == 0 {
        return Err(RuntimeError::new("guest call", "0x0", "null target"));
    }

    type Guest = unsafe extern "sysv64" fn(u64, u64, u64, u64, u64, u64) -> u64;
    // SAFETY: the manifest validates this mapped executable target and the console uses SysV64.
    let function: Guest = unsafe { std::mem::transmute(address as usize) };
    // SAFETY: the arguments are passed with the guest's declared SysV64 ABI.
    Ok(unsafe { function(args[0], args[1], args[2], args[3], args[4], args[5]) })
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
        mapping_count() + super::execution_dynamic::mapping_count(),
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
