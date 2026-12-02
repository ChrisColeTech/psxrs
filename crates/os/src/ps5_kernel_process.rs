//! Process-level libkernel queries only PS5 titles import.
//!
//! - `sceKernelHasTrinityMode` / `sceKernelIsTrinityMode`: whether the console is a PS5 Pro
//!   ("Trinity") and whether the title runs in its enhanced mode. The runtime models a base
//!   PS5: 0. reference-matched: rps5e `ps5hle/kernel_ext.rs:59-61,1215-1216`.
//! - `_sceKernelRtldThreadAtexitIncrement(dso)`: libc's `__cxa_thread_atexit` pins the module
//!   that registers a thread-local destructor: 0 for an address inside a loaded module, -1
//!   for one outside every module (null, stack, heap); the module's reference count does not
//!   change. `_sceKernelRtldThreadAtexitDecrement(dso)` returns nothing and never fails: 0.
//!   console-sourced through rps5e `ps5hle/modules.rs:846-864` ("measured on hardware").

use std::sync::Arc;

use crate::{ModuleRecord, Registry, RegistryError, Value};

const LIBRARY: &str = "libkernel";

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for (nid, name) in [
        ("yu17wG8L5FI", "sceKernelHasTrinityMode"),
        ("tU5e3f9gSiU", "sceKernelIsTrinityMode"),
    ] {
        registry.register_with_arity(LIBRARY, nid, name, 0, Arc::new(|_| Ok(Value::Integer(0))))?;
    }
    Ok(())
}

/// The thread-atexit module pins over the run's module table.
pub(crate) fn register_thread_atexit(
    registry: &mut Registry,
    modules: Vec<ModuleRecord>,
) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "Tz4RNUCBbGI",
        "_sceKernelRtldThreadAtexitIncrement",
        1,
        Arc::new(move |args| {
            let address = args.integer(0).unwrap_or(0);
            let inside = modules.iter().any(|module| holds(module, address));
            Ok(Value::Integer(if inside { 0 } else { u64::MAX }))
        }),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "8OnWXlgQlvo",
        "_sceKernelRtldThreadAtexitDecrement",
        1,
        Arc::new(|_| Ok(Value::Integer(0))),
    )
}

/// Whether `address` lies in the module's mapped range (first segment start to last end).
fn holds(module: &ModuleRecord, address: u64) -> bool {
    let low = module.segments.iter().map(|segment| segment.0).min();
    let high = module
        .segments
        .iter()
        .map(|segment| segment.0.saturating_add(segment.1))
        .max();
    let inside = matches!((low, high), (Some(low), Some(high)) if address >= low && address < high);
    inside && module.gate.is_open()
}
