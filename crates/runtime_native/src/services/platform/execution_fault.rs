use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::AtomicUsize;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH,
    EXCEPTION_POINTERS, RemoveVectoredExceptionHandler,
};

use super::execution::{count, decrement, increment};
use super::memory::last_error;
use crate::{
    LoadedPackage, NativeArgs, RawDispatcher, RuntimeError, Value, classify_illegal_instruction,
};

static HANDLERS: AtomicUsize = AtomicUsize::new(0);
static FAULTS: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: OnceLock<Mutex<Option<Active>>> = OnceLock::new();

#[derive(Clone)]
struct Active {
    raw: RawDispatcher,
    sites: BTreeMap<u64, (usize, String)>,
}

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
    if code == 0xC000_001D {
        // SAFETY: an illegal-instruction address identifies readable executable bytes.
        let bytes =
            unsafe { std::slice::from_raw_parts((*record).ExceptionAddress.cast::<u8>(), 8) };
        let _class = classify_illegal_instruction(code, bytes);
        if dispatch(context).is_ok() {
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        increment(&FAULTS);
    } else if code == 0xC000_0005 {
        increment(&FAULTS);
    }
    EXCEPTION_CONTINUE_SEARCH
}

fn dispatch(
    context: *mut windows_sys::Win32::System::Diagnostics::Debug::CONTEXT,
) -> Result<(), ()> {
    let active = ACTIVE
        .get()
        .ok_or(())?
        .lock()
        .map_err(|_| ())?
        .clone()
        .ok_or(())?;
    // SAFETY: context is non-null and live for the active handler callback.
    let (rip, number, registers) = unsafe {
        (
            (*context).Rip,
            (*context).Rax,
            [
                (*context).Rdi,
                (*context).Rsi,
                (*context).Rdx,
                (*context).Rcx,
                (*context).R8,
                (*context).R9,
            ],
        )
    };
    let (size, trap) = active.sites.get(&rip).ok_or(())?;
    let args = NativeArgs::new(registers.to_vec(), Vec::new(), Vec::new());
    let Value::Integer(result) = active.raw.call(trap, number, &args).map_err(|_| ())? else {
        return Err(());
    };
    // SAFETY: updates the supplied guest context to resume after the declared patch site.
    unsafe {
        (*context).Rax = result;
        (*context).Rip += *size as u64;
    }
    Ok(())
}

pub(crate) struct Handler(*mut c_void);

impl Handler {
    pub(crate) fn install(
        package: &LoadedPackage,
        raw: &RawDispatcher,
    ) -> Result<Self, RuntimeError> {
        let mut sites = BTreeMap::new();
        for patch in &package.manifest.patches {
            if patch.action == "runtime-dispatch" {
                sites.insert(patch.address, (patch.size, trap_name(&patch.original)?));
            }
        }
        let active = ACTIVE.get_or_init(|| Mutex::new(None));
        let mut guard = active
            .lock()
            .map_err(|_| RuntimeError::new("VEH", "state", "lock poisoned"))?;
        if guard.is_some() {
            return Err(RuntimeError::new("VEH", "state", "runtime already active"));
        }
        *guard = Some(Active {
            raw: raw.clone(),
            sites,
        });
        drop(guard);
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
    if let Some(active) = ACTIVE.get()
        && let Ok(mut guard) = active.lock()
    {
        *guard = None;
    }
}

pub(crate) fn fault_count() -> usize {
    count(&FAULTS)
}
