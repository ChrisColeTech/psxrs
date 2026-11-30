//! `scePthreadMutex{Lock,Trylock,Unlock,Destroy}` over the shared sync state, with the static
//! initializers PS4 libc uses: a handle of 0 (`PTHREAD_MUTEX_INITIALIZER`) or 1 (the adaptive
//! initializer) is turned into a real mutex on first lock, 2 marks a destroyed mutex.
//! reference-matched: shadPS4Plus `src/core/libraries/kernel/threads/mutex.cpp:17-35,82-116,
//! 248-306` (initializer values, default error-checking type, destroy and unlock rules).

use std::sync::Arc;

use crate::startup_attributes::read_pointer;
use crate::startup_sync::{MutexObject, Objects, State, current_thread, objects, wait};
use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
const NOT_PERMITTED: u64 = 0x8002_0001;
const BUSY: u64 = 0x8002_0010;
const DEADLOCK: u64 = 0x8002_000b;
const STATIC_DEFAULT: u64 = 0;
const STATIC_ADAPTIVE: u64 = 1;
const DESTROYED: u64 = 2;
/// Mutex types as `scePthreadMutexattrSettype` numbers them: error-checking, recursive, normal,
/// adaptive.
const ERROR_CHECK: u32 = 1;
const RECURSIVE: u32 = 2;
const ADAPTIVE: u32 = 4;

pub(crate) fn register(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    for (nid, name, blocking) in [
        ("9UK1vLZQft4", "scePthreadMutexLock", true),
        ("upoVrzMHFeE", "scePthreadMutexTrylock", false),
    ] {
        let state = Arc::clone(&state);
        registry.register(
            LIBKERNEL,
            nid,
            name,
            Arc::new(move |args| lock(args, &state, name, blocking)),
        )?;
    }
    let unlock = Arc::clone(&state);
    registry.register(
        LIBKERNEL,
        "tn3VlD0hG60",
        "scePthreadMutexUnlock",
        Arc::new(move |args| unlock_mutex(args, &unlock)),
    )?;
    registry.register(
        LIBKERNEL,
        "2Of0f+3mhhE",
        "scePthreadMutexDestroy",
        Arc::new(move |args| destroy(args, &state)),
    )
}

/// The mutex a handle names, creating it from a static initializer; `None` if destroyed.
fn resolve(
    args: &dyn Args,
    values: &mut Objects,
    pointer: u64,
) -> Result<Option<u64>, RegistryError> {
    let handle = read_pointer(args, pointer)?;
    let kind = match handle {
        DESTROYED => return Ok(None),
        STATIC_DEFAULT => ERROR_CHECK,
        STATIC_ADAPTIVE => ADAPTIVE,
        address => return Ok(Some(address)),
    };
    let mut object = Box::new(MutexObject {
        kind,
        ..MutexObject::default()
    });
    let address = (&mut *object as *mut MutexObject) as u64;
    args.write_memory(pointer, &address.to_le_bytes())?;
    values.mutexes.insert(address, object);
    Ok(Some(address))
}

fn lock(
    args: &dyn Args,
    state: &State,
    name: &'static str,
    blocking: bool,
) -> Result<Value, RegistryError> {
    let pointer = args.integer(0).unwrap_or(0);
    if pointer == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let thread = current_thread(args)?;
    let mut values = objects(state, name)?;
    let Some(address) = resolve(args, &mut values, pointer)? else {
        return Ok(Value::Integer(INVALID));
    };
    loop {
        let Some(object) = values.mutexes.get_mut(&address) else {
            return Ok(Value::Integer(INVALID));
        };
        if object.owner == 0 {
            object.owner = thread;
            object.depth = 1;
            return Ok(Value::Integer(0));
        }
        if object.owner == thread {
            if object.kind == RECURSIVE {
                object.depth = object.depth.saturating_add(1);
                return Ok(Value::Integer(0));
            }
            if object.kind == ERROR_CHECK || !blocking {
                return Ok(Value::Integer(if blocking { DEADLOCK } else { BUSY }));
            }
        }
        if !blocking {
            return Ok(Value::Integer(BUSY));
        }
        values = wait(state, values, name)?;
    }
}

fn unlock_mutex(args: &dyn Args, state: &State) -> Result<Value, RegistryError> {
    let address = read_pointer(args, args.integer(0).unwrap_or(0))?;
    if address == DESTROYED {
        return Ok(Value::Integer(INVALID));
    }
    if address == STATIC_DEFAULT || address == STATIC_ADAPTIVE {
        return Ok(Value::Integer(NOT_PERMITTED));
    }
    let thread = current_thread(args)?;
    let mut values = objects(state, "scePthreadMutexUnlock")?;
    let Some(object) = values.mutexes.get_mut(&address) else {
        return Ok(Value::Integer(INVALID));
    };
    if object.owner != thread {
        return Ok(Value::Integer(NOT_PERMITTED));
    }
    object.depth -= 1;
    if object.depth == 0 {
        object.owner = 0;
        drop(values);
        state.wake.notify_all();
    }
    Ok(Value::Integer(0))
}

fn destroy(args: &dyn Args, state: &State) -> Result<Value, RegistryError> {
    let pointer = args.integer(0).unwrap_or(0);
    if pointer == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let address = read_pointer(args, pointer)?;
    if address == STATIC_DEFAULT || address == STATIC_ADAPTIVE {
        return Ok(Value::Integer(0));
    }
    let mut values = objects(state, "scePthreadMutexDestroy")?;
    match values.mutexes.get(&address) {
        None => return Ok(Value::Integer(INVALID)),
        Some(object) if object.owner != 0 => return Ok(Value::Integer(BUSY)),
        Some(_) => {}
    }
    values.mutexes.remove(&address);
    args.write_memory(pointer, &DESTROYED.to_le_bytes())?;
    Ok(Value::Integer(0))
}
