use std::sync::OnceLock;

use windows_sys::Win32::System::Diagnostics::Debug::CONTEXT;
use windows_sys::Win32::System::Threading::{ExitThread, GetCurrentThreadId};

static WORKER_EXIT: OnceLock<usize> = OnceLock::new();

pub(crate) fn is_stop(error: &os::RegistryError) -> bool {
    error.kind == os::LIFECYCLE_STOP
}

pub(crate) fn main_thread() -> u32 {
    // SAFETY: reads the current OS thread identifier into a plain output value.
    unsafe { GetCurrentThreadId() }
}

/// Ends a guest worker thread whose blocked HLE waiter was broken by the
/// lifecycle stop: the refusal is the caller-visible result, so the worker
/// frame is abandoned at the exit trampoline instead of trapping.
pub(crate) fn break_worker(context: *mut CONTEXT) {
    // SAFETY: the kernel supplied a live guest context; execution resumes at the exit trampoline.
    unsafe {
        (*context).Rcx = 0;
        (*context).Rip = exit_address() as u64;
    }
}

fn exit_address() -> usize {
    let pointer: extern "sysv64" fn() = worker_exit;
    *WORKER_EXIT.get_or_init(|| pointer as usize)
}

extern "sysv64" fn worker_exit() {
    // SAFETY: ExitThread ends this guest worker thread and never returns.
    unsafe { ExitThread(0) };
}

/// Handles a refused import: a lifecycle-stop refusal ends a worker at the
/// exit trampoline (the refusal is its caller-visible result); any other
/// refusal is the named fail-loud guest trap.
pub(crate) fn dispatch_refusal(
    context: *mut CONTEXT,
    error: &os::RegistryError,
    session_main_thread: u32,
) -> Result<(), ()> {
    if is_stop(error) && main_thread() != session_main_thread {
        break_worker(context);
        return Ok(());
    }
    eprintln!("native import trap: {error}");
    Err(())
}

pub(crate) fn refused(detail: impl Into<String>) -> os::RegistryError {
    os::RegistryError::new(os::LIFECYCLE_STOP, "native guest call", detail)
}
