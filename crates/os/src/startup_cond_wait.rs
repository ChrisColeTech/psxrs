//! Condition waits: `scePthreadCondWait` releases the caller's mutex, sleeps until a signal or
//! broadcast reaches it and takes the mutex again; `scePthreadCondTimedwait` also ends after
//! `usec` microseconds (argument 2) with ETIMEDOUT, the mutex held again. A mutex the caller
//! does not hold is EPERM. reference-matched: shadPS4Plus `kernel/threads/condvar.cpp:173-178,
//! 367-368` (`THR_RELTIME`), `orbis_error.h` (ETIMEDOUT = 60).

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::startup_attributes::read_pointer;
use crate::startup_cond::condition;
use crate::startup_mutex::image;
use crate::startup_sync::{State, current_thread, objects, wait, wait_until};
use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
const TIMED_OUT: u64 = 0x8002_003c;
const NOT_PERMITTED: u64 = 0x8002_0001;

pub(crate) fn register(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "WKAXJ4XBPQ4",
        "scePthreadCondWait",
        Arc::new({
            let state = Arc::clone(&state);
            move |args| wait_call(args, &state, false, false)
        }),
    )?;
    registry.register(
        LIBKERNEL,
        "BmMjYxmew1w",
        "scePthreadCondTimedwait",
        Arc::new(move |args| wait_call(args, &state, true, false)),
    )
}

/// A condition wait, timed (`usec` in argument 2) or not; `protocol` for the lift image's call
/// (`startup_mutex/image.rs`).
pub(crate) fn wait_call(
    args: &dyn Args,
    state: &State,
    timed: bool,
    protocol: bool,
) -> Result<Value, RegistryError> {
    if !timed {
        return cond_wait(args, state, None, "scePthreadCondWait", protocol);
    }
    let wait = Duration::from_micros(args.integer(2).unwrap_or(0));
    let deadline = Instant::now().checked_add(wait);
    cond_wait(args, state, deadline, "scePthreadCondTimedwait", protocol)
}

fn cond_wait(
    args: &dyn Args,
    state: &State,
    deadline: Option<Instant>,
    name: &'static str,
    protocol: bool,
) -> Result<Value, RegistryError> {
    let mutex = read_pointer(args, args.integer(1).unwrap_or(0))?;
    let thread = current_thread(args)?;
    let mut values = objects(state, name)?;
    let mut result = 0;
    let condition = condition(args, state, &mut values, args.integer(0).unwrap_or(0))?;
    if !values.conditions.contains_key(&condition) || !values.mutexes.contains_key(&mutex) {
        return Ok(Value::Integer(INVALID));
    }
    if protocol && !image::adopt(args, &mut values, mutex)? {
        return Ok(Value::Integer(image::RETRY));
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
    // The mutex stays the host's until this thread has it again.
    object.image.pinned += 1;
    // Its waiters go on once this thread sleeps and so lets go of the state lock.
    object.wake.notify_all();
    let Some(object) = values.conditions.get_mut(&condition) else {
        return Ok(Value::Integer(INVALID));
    };
    // Once it is woken, the condition can be gone, or another one can be at its address. A host
    // wake-up that nobody asked for sets nothing, so the thread sleeps again.
    let (waiter, wake) = (object.enter(), Arc::clone(&object.wake));
    while !waiter.woken() {
        let (held, timed_out) = wait_until(state, &wake, values, deadline, name)?;
        values = held;
        // A wake that arrived with the deadline still belongs to this waiter.
        if timed_out && !waiter.woken() {
            // Nobody has woken it, so it is still one of the condition's waiters, and that
            // keeps the condition from being destroyed.
            if let Some(object) = values.conditions.get_mut(&condition) {
                object.leave(&waiter);
            }
            result = TIMED_OUT;
            break;
        }
    }
    loop {
        let Some(object) = values.mutexes.get_mut(&mutex) else {
            return Ok(Value::Integer(INVALID));
        };
        if object.owner == 0 {
            object.owner = thread;
            object.depth = depth;
            object.image.pinned = object.image.pinned.saturating_sub(1);
            return Ok(Value::Integer(result));
        }
        let wake = Arc::clone(&object.wake);
        values = wait(state, &wake, values, name)?;
    }
}
