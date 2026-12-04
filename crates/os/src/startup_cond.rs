use std::sync::Arc;

use crate::startup_attributes::read_pointer;
use crate::startup_mutex::image;
use crate::startup_sync::{ConditionObject, State, objects};
use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
use crate::startup_mutex::make::COND_SEAL;

pub(crate) fn register(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    register_init(registry, Arc::clone(&state))?;
    crate::startup_cond_wait::register(registry, Arc::clone(&state))?;
    register_wake(
        registry,
        "kDh-NfxgMtE",
        "scePthreadCondSignal",
        Arc::clone(&state),
        false,
    )?;
    register_wake(
        registry,
        "JGgj7Uvrl+A",
        "scePthreadCondBroadcast",
        Arc::clone(&state),
        true,
    )?;
    register_destroy(registry, state)
}

fn register_init(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "2Tb92quprl0",
        "scePthreadCondInit",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let mut values = objects(&state, "scePthreadCondInit")?;
            let address = create(args, &state, &mut values)?;
            args.write_memory(output, &address.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}

/// The condition at `*pointer`, created on first use when it holds the static initializer (0):
/// shadPS4Plus `threads/condvar.cpp` (`CHECK_AND_INIT_COND`, `init_static`). Neptunia x Senran
/// Kagura's `__cxa_guard_release` broadcasts a static condition no thread ever waited on.
pub(crate) fn condition(
    args: &dyn Args,
    state: &State,
    values: &mut crate::startup_sync::Objects,
    pointer: u64,
) -> Result<u64, RegistryError> {
    let address = read_pointer(args, pointer)?;
    if address != 0 {
        return Ok(address);
    }
    let address = create(args, state, values)?;
    args.write_memory(pointer, &address.to_le_bytes())?;
    Ok(address)
}

/// A new condition: a zeroed slot in guest memory (`guest_objects`), sealed `COND_SEAL ^ address`
/// at the mutexes' `MAGIC_AT`, so that the lift image's F6 code can find its sequence word at
/// `WORD_AT` (docs/waves/RUNTIME-LANE.md, F6).
fn create(
    args: &dyn Args,
    state: &State,
    values: &mut crate::startup_sync::Objects,
) -> Result<u64, RegistryError> {
    let address = state.memory.allocate(args, "scePthreadCondInit")?;
    let seal = COND_SEAL ^ address;
    args.write_memory(address + image::MAGIC_AT, &seal.to_le_bytes())?;
    let object = Box::<ConditionObject>::default();
    values.conditions.insert(address, object);
    Ok(address)
}

fn register_wake(
    registry: &mut Registry,
    nid: &str,
    name: &'static str,
    state: State,
    broadcast: bool,
) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        nid,
        name,
        Arc::new(move |args| {
            let mut values = objects(&state, name)?;
            let address = condition(args, &state, &mut values, args.integer(0).unwrap_or(0))?;
            let Some(object) = values.conditions.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            object.wake(broadcast);
            // Every waiter of this condition looks whether it is one of those just woken.
            let wake = Arc::clone(&object.wake);
            drop(values);
            wake.notify_all();
            Ok(Value::Integer(0))
        }),
    )
}

fn register_destroy(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "g+PZd2hiacg",
        "scePthreadCondDestroy",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let address = read_pointer(args, pointer)?;
            let mut values = objects(&state, "scePthreadCondDestroy")?;
            if values
                .conditions
                .get(&address)
                .is_some_and(|object| object.waiters() != 0)
            {
                return Ok(Value::Integer(INVALID));
            }
            if values.conditions.remove(&address).is_none() {
                return Ok(Value::Integer(INVALID));
            }
            args.write_memory(address + image::MAGIC_AT, &0u64.to_le_bytes())?;
            state.memory.release(address, "scePthreadCondDestroy")?;
            args.write_memory(pointer, &1u64.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}
