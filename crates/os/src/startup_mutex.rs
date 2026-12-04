//! `scePthreadMutex{Lock,Trylock,Unlock,Destroy}` over the shared sync state, with the static
//! initializers PS4 libc uses: a handle of 0 (`PTHREAD_MUTEX_INITIALIZER`) or 1 (the adaptive
//! initializer) is turned into a real mutex on first lock, 2 marks a destroyed mutex.
//! reference-matched: shadPS4Plus `src/core/libraries/kernel/threads/mutex.cpp:17-35,82-116,
//! 248-306` (initializer values, default error-checking type, destroy and unlock rules).
//! `scePthreadMutexTimedlock(mutex, microseconds)` is ETIMEDOUT when its time passes, also for
//! a relock by the owner; a recursive mutex is taken again. reference-matched: rps5e
//! `ps5hle/pthread/sync.rs:394-418, 958-965`; shadPS4Plus `mutex.cpp:459`. Also `image.rs`'s.

pub mod image;
pub mod make;

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::startup_attributes::read_pointer;
use crate::startup_sync::{Objects, State, create_mutex, current_thread, objects, wait_until};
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
const TIMED_OUT: u64 = 0x8002_003c;

/// How long a lock call waits for a mutex that is held.
#[derive(Clone, Copy, PartialEq)]
enum Patience {
    None,
    Forever,
    /// The second argument, a `u32`.
    Microseconds,
}

#[derive(Clone, Copy)]
enum Call {
    Lock(Patience),
    Unlock,
    Destroy,
}

pub(crate) fn register(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    for (nid, name, call) in [
        (
            "9UK1vLZQft4",
            "scePthreadMutexLock",
            Call::Lock(Patience::Forever),
        ),
        (
            "upoVrzMHFeE",
            "scePthreadMutexTrylock",
            Call::Lock(Patience::None),
        ),
        (
            "IafI2PxcPnQ",
            "scePthreadMutexTimedlock",
            Call::Lock(Patience::Microseconds),
        ),
        ("tn3VlD0hG60", "scePthreadMutexUnlock", Call::Unlock),
        ("2Of0f+3mhhE", "scePthreadMutexDestroy", Call::Destroy),
    ] {
        let state = Arc::clone(&state);
        let function = Arc::new(move |args: &dyn Args| run(args, &state, name, call, false));
        registry.register(LIBKERNEL, nid, name, function)?;
    }
    image::register(registry, &state)?;
    make::register(registry, &state)
}

fn run(
    args: &dyn Args,
    state: &State,
    name: &'static str,
    call: Call,
    protocol: bool,
) -> Result<Value, RegistryError> {
    match call {
        Call::Lock(patience) => lock(args, state, name, patience, protocol),
        Call::Unlock => unlock_mutex(args, state, protocol),
        Call::Destroy => image::destroy(args, state, protocol),
    }
}

/// The mutex a handle names, creating it from a static initializer; `None` if destroyed.
fn resolve(
    args: &dyn Args,
    state: &State,
    values: &mut Objects,
    pointer: u64,
    name: &str,
) -> Result<Option<u64>, RegistryError> {
    let handle = read_pointer(args, pointer)?;
    let kind = match handle {
        DESTROYED => return Ok(None),
        STATIC_DEFAULT => ERROR_CHECK,
        STATIC_ADAPTIVE => ADAPTIVE,
        address => return Ok(Some(address)),
    };
    let address = create_mutex(args, state, values, kind, name)?;
    args.write_memory(pointer, &address.to_le_bytes())?;
    Ok(Some(address))
}

fn lock(
    args: &dyn Args,
    state: &State,
    name: &'static str,
    patience: Patience,
    protocol: bool,
) -> Result<Value, RegistryError> {
    let pointer = args.integer(0).unwrap_or(0);
    if pointer == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let blocking = patience != Patience::None;
    let deadline = (patience == Patience::Microseconds).then(|| {
        let limit = args.integer(1).unwrap_or(0) as u32;
        Instant::now() + Duration::from_micros(u64::from(limit))
    });
    let thread = current_thread(args)?;
    let mut values = objects(state, name)?;
    let Some(address) = resolve(args, state, &mut values, pointer, name)? else {
        return Ok(Value::Integer(INVALID));
    };
    if protocol && !image::adopt(args, &mut values, address)? {
        return Ok(Value::Integer(image::RETRY));
    }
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
            // A timed relock by the owner waits out its time, whatever the mutex's type.
            if deadline.is_none() && (object.kind == ERROR_CHECK || !blocking) {
                return Ok(Value::Integer(if blocking { DEADLOCK } else { BUSY }));
            }
        }
        if !blocking {
            return Ok(Value::Integer(BUSY));
        }
        object.image.waiters += 1;
        let wake = Arc::clone(&object.wake);
        let (next, late) = wait_until(state, &wake, values, deadline, name)?;
        values = next;
        if let Some(object) = values.mutexes.get_mut(&address) {
            // A mutex made again at this address while the thread slept has none counted.
            object.image.waiters = object.image.waiters.saturating_sub(1);
        }
        if late {
            image::release_if_idle(args, &mut values, address)?;
            return Ok(Value::Integer(TIMED_OUT));
        }
    }
}

fn unlock_mutex(args: &dyn Args, state: &State, protocol: bool) -> Result<Value, RegistryError> {
    let address = read_pointer(args, args.integer(0).unwrap_or(0))?;
    if address == DESTROYED {
        return Ok(Value::Integer(INVALID));
    }
    if address == STATIC_DEFAULT || address == STATIC_ADAPTIVE {
        return Ok(Value::Integer(NOT_PERMITTED));
    }
    let thread = current_thread(args)?;
    let mut values = objects(state, "scePthreadMutexUnlock")?;
    if protocol && !image::adopt(args, &mut values, address)? {
        return Ok(Value::Integer(image::RETRY));
    }
    let holds = |object: &&mut crate::startup_sync::MutexObject| object.owner == thread;
    let Some(object) = values.mutexes.get_mut(&address).filter(holds) else {
        return Ok(Value::Integer(image::refused(&values, address, thread)));
    };
    object.depth -= 1;
    if object.depth == 0 {
        object.owner = 0;
        let wake = Arc::clone(&object.wake);
        image::release_if_idle(args, &mut values, address)?;
        drop(values);
        wake.notify_all();
    }
    Ok(Value::Integer(0))
}
