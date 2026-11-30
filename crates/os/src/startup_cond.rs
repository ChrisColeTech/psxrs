use std::sync::Arc;

use crate::startup_attributes::read_pointer;
use crate::startup_sync::{ConditionObject, State, current_thread, objects, wait};
use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
const NOT_PERMITTED: u64 = 0x8002_0001;

pub(crate) fn register(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    register_init(registry, Arc::clone(&state))?;
    register_wait(registry, Arc::clone(&state))?;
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
            let mut object = Box::<ConditionObject>::default();
            let address = (&mut *object as *mut ConditionObject) as u64;
            args.write_memory(output, &address.to_le_bytes())?;
            objects(&state, "scePthreadCondInit")?
                .conditions
                .insert(address, object);
            Ok(Value::Integer(0))
        }),
    )
}

fn register_wait(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "WKAXJ4XBPQ4",
        "scePthreadCondWait",
        Arc::new(move |args| cond_wait(args, &state)),
    )
}

fn cond_wait(args: &dyn Args, state: &State) -> Result<Value, RegistryError> {
    let condition = read_pointer(args, args.integer(0).unwrap_or(0))?;
    let mutex = read_pointer(args, args.integer(1).unwrap_or(0))?;
    let thread = current_thread(args)?;
    let mut values = objects(state, "scePthreadCondWait")?;
    if !values.conditions.contains_key(&condition) || !values.mutexes.contains_key(&mutex) {
        return Ok(Value::Integer(INVALID));
    }
    let Some(object) = values.mutexes.get_mut(&mutex) else {
        return Ok(Value::Integer(INVALID));
    };
    if object.owner != thread {
        return Ok(Value::Integer(NOT_PERMITTED));
    }
    let depth = object.depth;
    object.owner = 0;
    object.depth = 0;
    if let Some(object) = values.conditions.get_mut(&condition) {
        object.waiters += 1;
    }
    state.wake.notify_all();
    loop {
        let Some(object) = values.conditions.get_mut(&condition) else {
            return Ok(Value::Integer(INVALID));
        };
        if object.wakes != 0 {
            object.wakes -= 1;
            object.waiters -= 1;
            break;
        }
        values = wait(state, values, "scePthreadCondWait")?;
    }
    loop {
        let Some(object) = values.mutexes.get_mut(&mutex) else {
            return Ok(Value::Integer(INVALID));
        };
        if object.owner == 0 {
            object.owner = thread;
            object.depth = depth;
            return Ok(Value::Integer(0));
        }
        values = wait(state, values, "scePthreadCondWait")?;
    }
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
            let address = read_pointer(args, args.integer(0).unwrap_or(0))?;
            let mut values = objects(&state, name)?;
            let Some(object) = values.conditions.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            object.wakes = if broadcast {
                object.waiters
            } else {
                object.wakes.saturating_add(1).min(object.waiters)
            };
            drop(values);
            state.wake.notify_all();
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
                .is_some_and(|object| object.waiters != 0)
            {
                return Ok(Value::Integer(INVALID));
            }
            if values.conditions.remove(&address).is_none() {
                return Ok(Value::Integer(INVALID));
            }
            args.write_memory(pointer, &1u64.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}
