//! Thread-specific destructors as a thread finishes. The backend's runner, on the finishing
//! guest thread and after the `_sceKernelSetThreadDtors` hook, asks `thread_specific_next(out)`
//! until it answers 0: each 1 writes one `(destructor, value)` pair to `out` (two u64), and the
//! runner calls `destructor(value)` on that thread. The key's value is cleared before its
//! destructor is handed out; a destructor that sets values again is served by the next pass, up
//! to four passes over the keys; then the thread's remaining values are dropped. A value under a
//! deleted key, a null value and a key without a destructor are cleared without a call.
//! reference-matched: shadPS4Plus `kernel/threads/pthread_spec.cpp:12,44-91` (four iterations,
//! the seqno check, cleared before the call), AnyPS5-ps4 `Pthread/src/Thread.cpp:556-577` (after
//! the destructor hook).

use std::sync::Arc;

use crate::startup_sync::current_thread;
use crate::startup_thread_specific::{KEYS, Keys};
use crate::{Args, Registry, RegistryError, Value};

/// The runtime's own library: calls a backend's runner makes, never a title's import.
pub const RUNTIME_LIBRARY: &str = "psxrs-runtime";
pub const THREAD_SPECIFIC_NEXT: &str = "thread_specific_next";
const PASSES: u32 = 4;

pub(crate) fn register(registry: &mut Registry, keys: &Keys) -> Result<(), RegistryError> {
    let keys = keys.clone();
    registry.register(
        RUNTIME_LIBRARY,
        THREAD_SPECIFIC_NEXT,
        THREAD_SPECIFIC_NEXT,
        Arc::new(move |args| next(args, &keys).map(Value::Integer)),
    )
}

fn next(args: &dyn Args, keys: &Keys) -> Result<u64, RegistryError> {
    let output = args.integer(0).unwrap_or(0);
    if output == 0 {
        return Err(RegistryError::new(THREAD_SPECIFIC_NEXT, "output", "null"));
    }
    let thread = current_thread(args)?;
    let mut table = keys.lock()?;
    let (mut pass, mut cursor) = table.finishing.remove(&thread).unwrap_or((0, 0));
    while pass < PASSES {
        let Some(key) = (cursor..KEYS).find(|key| table.values.contains_key(&(thread, *key)))
        else {
            // The pass is over; another starts only if a destructor set a value again.
            if !table.values.keys().any(|(owner, _)| *owner == thread) {
                break;
            }
            (pass, cursor) = (pass + 1, 0);
            continue;
        };
        cursor = key + 1;
        let (value, set_under) = table.values.remove(&(thread, key)).unwrap_or((0, 0));
        let (allocated, sequence, destructor) = table.keys[key];
        if allocated && sequence == set_under && value != 0 && destructor != 0 {
            let mut pair = [0u8; 16];
            pair[..8].copy_from_slice(&destructor.to_le_bytes());
            pair[8..].copy_from_slice(&value.to_le_bytes());
            args.write_memory(output, &pair)?;
            table.finishing.insert(thread, (pass, cursor));
            return Ok(1);
        }
    }
    table.values.retain(|(owner, _), _| *owner != thread);
    Ok(0)
}
