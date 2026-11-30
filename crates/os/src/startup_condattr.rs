//! `scePthreadCondattr*`: condition-variable attribute objects. Each attribute is a host object whose
//! address is written to the caller's handle; its only state is the clock (default realtime) and the
//! process-shared flag (always private). reference-matched: shadPS4Plus
//! `src/core/libraries/kernel/threads/condvar.cpp:19-22,282-318` (defaults, validation, ids);
//! errors are the `sce` form of EINVAL, `0x80020016`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::startup_attributes::read_pointer;
use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
/// Realtime, virtual, profiling and monotonic: the clocks a condition attribute accepts.
const CLOCKS: [u64; 4] = [0, 1, 2, 4];

type Objects = Arc<Mutex<BTreeMap<u64, Box<u32>>>>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let objects = Objects::default();
    let state = Arc::clone(&objects);
    registry.register(
        LIBKERNEL,
        "m5-2bsNfv7s",
        "scePthreadCondattrInit",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let object = Box::new(0u32);
            let address = (&*object as *const u32) as u64;
            args.write_memory(output, &address.to_le_bytes())?;
            lock(&state, "scePthreadCondattrInit")?.insert(address, object);
            Ok(Value::Integer(0))
        }),
    )?;
    let state = Arc::clone(&objects);
    registry.register(
        LIBKERNEL,
        "waPcxYiR3WA",
        "scePthreadCondattrDestroy",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let Some(address) = handle(args, pointer)? else {
                return Ok(Value::Integer(INVALID));
            };
            if lock(&state, "scePthreadCondattrDestroy")?
                .remove(&address)
                .is_none()
            {
                return Ok(Value::Integer(INVALID));
            }
            args.write_memory(pointer, &0u64.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        LIBKERNEL,
        "c-bxj027czs",
        "scePthreadCondattrSetclock",
        Arc::new(move |args| {
            let clock = args.integer(1).unwrap_or(u64::MAX);
            let Some(address) = handle(args, args.integer(0).unwrap_or(0))? else {
                return Ok(Value::Integer(INVALID));
            };
            let mut values = lock(&objects, "scePthreadCondattrSetclock")?;
            match values.get_mut(&address) {
                Some(value) if CLOCKS.contains(&clock) => {
                    **value = clock as u32;
                    Ok(Value::Integer(0))
                }
                _ => Ok(Value::Integer(INVALID)),
            }
        }),
    )
}

/// The attribute address a non-null handle holds, or `None` for a null pointer or null handle.
fn handle(args: &dyn Args, pointer: u64) -> Result<Option<u64>, RegistryError> {
    if pointer == 0 {
        return Ok(None);
    }
    let address = read_pointer(args, pointer)?;
    Ok((address != 0).then_some(address))
}

fn lock<'a>(
    objects: &'a Objects,
    name: &'static str,
) -> Result<std::sync::MutexGuard<'a, BTreeMap<u64, Box<u32>>>, RegistryError> {
    objects
        .lock()
        .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
}
