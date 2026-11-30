//! libc's thread-lifecycle callbacks, each registered once; a null callback or a second
//! registration fails by name.
//! - `_sceKernelSetThreadDtors(callback)`: the function every guest thread calls on itself as it
//!   finishes (its thread-local destructors); handed to the backend as the thread-exit hook.
//! - `_sceKernelSetThreadAtexitCount(callback)`, `_sceKernelSetThreadAtexitReport(callback)`:
//!   the kernel's diagnostic hooks for a thread's pending atexit handlers; recorded, and called
//!   by nothing (as in AnyPS5).
//!
//! reference-matched: AnyPS5-ps4 `libkernel/System/src/Rtld.cpp:115-125,143-153`,
//! `Pthread/src/Thread.cpp:56-59,556-577,588-589` (registered once; only the destructor callback
//! is called, in `finishThread` before the key destructors); shadPS4Plus
//! `kernel/threads/pthread.cpp:27-32`; PS4Recomp `ps4_kernel_sys.c:231-244`.

use std::sync::{Arc, Mutex};

use crate::{Args, GuestCall, Registry, RegistryError, Value};

/// (NID, name, handed to the backend as the thread-exit hook).
const CALLBACKS: &[(&str, &str, bool)] = &[
    ("rNhWz+lvOMU", "_sceKernelSetThreadDtors", true),
    ("pB-yGZ2nQ9o", "_sceKernelSetThreadAtexitCount", false),
    ("WhCc1w3EhSI", "_sceKernelSetThreadAtexitReport", false),
];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for &(nid, name, exit_hook) in CALLBACKS {
        let registered = Arc::new(Mutex::new(None::<u64>));
        registry.register_with_arity(
            "libkernel",
            nid,
            name,
            1,
            Arc::new(move |args| register_once(args, name, exit_hook, &registered)),
        )?;
    }
    Ok(())
}

fn register_once(
    args: &dyn Args,
    name: &'static str,
    exit_hook: bool,
    registered: &Mutex<Option<u64>>,
) -> Result<Value, RegistryError> {
    let entry = args.integer(0).unwrap_or(0);
    if entry == 0 {
        return Err(RegistryError::new(name, "callback", "null"));
    }
    let mut registered = registered
        .lock()
        .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))?;
    if let Some(previous) = *registered {
        let detail = format!("already registered ({previous:#x})");
        return Err(RegistryError::new(name, "callback", detail));
    }
    if exit_hook {
        args.guest_call(GuestCall::ThreadExitHook { entry })?;
    }
    *registered = Some(entry);
    Ok(Value::Integer(0))
}
