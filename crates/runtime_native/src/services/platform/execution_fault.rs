use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::AtomicUsize;

use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH,
    EXCEPTION_POINTERS, RemoveVectoredExceptionHandler,
};

use super::execution::{count, decrement, increment};
use super::execution_active::{self, Active, HandlerConfig};
use super::memory::last_error;
use crate::{LoadedPackage, RawDispatcher, RuntimeError, classify_illegal_instruction};

static HANDLERS: AtomicUsize = AtomicUsize::new(0);
static FAULTS: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn handler(information: *mut EXCEPTION_POINTERS) -> i32 {
    if information.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    // SAFETY: Windows supplies valid pointers for the duration of this callback.
    let record = unsafe { (*information).ExceptionRecord };
    // SAFETY: Windows supplies valid pointers for the duration of this callback.
    let context = unsafe { (*information).ContextRecord };
    if record.is_null() || context.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    // SAFETY: record remains live during the callback.
    let code = unsafe { (*record).ExceptionCode } as u32;
    if code == 0x8000_0003 && dispatch_boundary(record, context).is_ok() {
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    if code == 0x8000_0003 && dispatch_import(record, context).is_ok() {
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    if code == 0xC000_001D {
        // SAFETY: an illegal-instruction address identifies readable executable bytes.
        let bytes =
            unsafe { std::slice::from_raw_parts((*record).ExceptionAddress.cast::<u8>(), 8) };
        let _class = classify_illegal_instruction(code, bytes);
        if dispatch_raw(context).is_ok() {
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        increment(&FAULTS);
    } else if code == 0xC000_0005 {
        // SAFETY: Windows supplies the fault context and exception parameters during this callback.
        let (rip, address, operation) = unsafe {
            (
                (*context).Rip,
                (*record).ExceptionInformation[1],
                (*record).ExceptionInformation[0],
            )
        };
        if active_guest_rip(rip) {
            increment(&FAULTS);
            eprintln!(
                "native access trap: rip={rip:#x} address={address:#x} operation={operation}"
            );
        }
    }
    EXCEPTION_CONTINUE_SEARCH
}

fn dispatch_boundary(
    record: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_RECORD,
    context: *mut windows_sys::Win32::System::Diagnostics::Debug::CONTEXT,
) -> Result<(), ()> {
    let active = execution_active::current()?;
    super::execution_boundary::dispatch(record, context, active.boundary, &active.boundary_hit)
}

fn active_guest_rip(rip: u64) -> bool {
    execution_active::contains_rip(rip)
}

fn dispatch_import(
    record: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_RECORD,
    context: *mut windows_sys::Win32::System::Diagnostics::Debug::CONTEXT,
) -> Result<(), ()> {
    let active = execution_active::current()?;
    super::execution_call_args::dispatch(
        record,
        context,
        &active.imports,
        &active.registry,
        active.dynamic,
        active.guest_calls,
        active.main_thread,
    )
}

fn dispatch_raw(
    context: *mut windows_sys::Win32::System::Diagnostics::Debug::CONTEXT,
) -> Result<(), ()> {
    let active = execution_active::current()?;
    super::execution_raw::dispatch(context, &active.sites, &active.raw)
}

pub(crate) struct Handler(*mut c_void);

impl Handler {
    pub(crate) fn install(
        package: &LoadedPackage,
        raw: &RawDispatcher,
        config: HandlerConfig,
    ) -> Result<Self, RuntimeError> {
        let mut sites = BTreeMap::new();
        let ranges = package
            .manifest
            .modules
            .iter()
            .flat_map(|module| &module.segments)
            .map(|segment| (segment.address, segment.address + segment.size))
            .collect();
        for patch in &package.manifest.patches {
            if patch.action == "runtime-dispatch" {
                sites.insert(patch.address, (patch.size, trap_name(&patch.original)?));
            }
        }
        execution_active::set(Active {
            raw: raw.clone(),
            sites,
            imports: config.imports,
            registry: config.registry,
            dynamic: config.dynamic,
            guest_calls: config.guest_calls,
            ranges,
            boundary: config.boundary,
            boundary_hit: config.boundary_hit,
            main_thread: config.main_thread,
        })?;
        // SAFETY: installs a runtime handler retained for removal by Self.
        let handle = unsafe { AddVectoredExceptionHandler(1, Some(handler)) };
        if handle.is_null() {
            clear_active();
            return Err(last_error("VEH", "installation failed").into());
        }
        increment(&HANDLERS);
        Ok(Self(handle))
    }

    pub(crate) fn count() -> usize {
        count(&HANDLERS)
    }
}

impl Drop for Handler {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: this is the live handle uniquely owned by this object.
            if unsafe { RemoveVectoredExceptionHandler(self.0) } != 0 {
                decrement(&HANDLERS);
                self.0 = std::ptr::null_mut();
                clear_active();
            }
        }
    }
}

fn trap_name(original: &str) -> Result<String, RuntimeError> {
    match original {
        value if value.starts_with("0f05") => Ok("syscall".to_owned()),
        value if value.starts_with("0f34") => Ok("sysenter".to_owned()),
        value if value.starts_with("cd") => Ok("int".to_owned()),
        "cc" => Ok("int3".to_owned()),
        "f1" => Ok("icebp".to_owned()),
        _ => Err(RuntimeError::new(
            "raw dispatcher",
            original,
            "unknown rewritten opcode",
        )),
    }
}

fn clear_active() {
    execution_active::clear();
}

pub(crate) fn fault_count() -> usize {
    count(&FAULTS)
}
