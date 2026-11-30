//! Kernel semaphores: `sceKernelCreateSema`, `...WaitSema`, `...PollSema`, `...SignalSema`,
//! `...DeleteSema`. A semaphore counts tokens up to its maximum; a wait takes `need` tokens or
//! blocks until a signal leaves enough (or its timeout passes: ETIMEDOUT, and a zero timeout
//! answers at once), a poll answers EBUSY instead of blocking, a signal past the maximum is EINVAL,
//! and delete wakes its waiters with EACCES. Waiters take tokens as they wake, not strictly in
//! arrival order (shadPS4 hands them out FIFO or by priority). Handles are this runtime's ids.
//! reference-matched: shadPS4Plus `kernel/threads/semaphore.cpp:22,38-90` (take, EBUSY, zero
//! timeout, the maximum), `:192-260` (EINVAL for a null name, attributes above 2, a negative
//! initial count, a maximum below 1 or under the initial count; ESRCH for an unknown handle).

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::startup_blocking::{Handles, Timeout, step};
use crate::startup_sync::State;
use crate::{Args, Registry, RegistryError, Value};

const NO_SUCH: u64 = 0x8002_0003;
const ACCESS: u64 = 0x8002_000d;
const BUSY: u64 = 0x8002_0010;
const INVALID: u64 = 0x8002_0016;
const TIMED_OUT: u64 = 0x8002_003c;

struct Count {
    tokens: i32,
    maximum: i32,
    deleted: bool,
}

struct Entry {
    count: Mutex<Count>,
    wake: Condvar,
}

impl Entry {
    fn lock(&self) -> Result<MutexGuard<'_, Count>, RegistryError> {
        self.count.lock().map_err(|_| poisoned())
    }
}

type Semaphores = Handles<Entry>;

fn poisoned() -> RegistryError {
    RegistryError::new("semaphores", "state", "lock poisoned")
}

fn signed(args: &dyn Args, index: usize) -> i32 {
    args.integer(index).unwrap_or(0) as u32 as i32
}

pub(crate) fn register(registry: &mut Registry, sync: State) -> Result<(), RegistryError> {
    let semaphores = Semaphores::default();
    let state = semaphores.clone();
    registry.register(
        "libkernel",
        "188x57JYp0g",
        "sceKernelCreateSema",
        Arc::new(move |args| {
            let (output, name) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            let attribute = args.integer(2).unwrap_or(0) as u32;
            let (initial, maximum) = (signed(args, 3), signed(args, 4));
            if output == 0 || name == 0 || attribute > 2 || initial < 0 || maximum <= 0 {
                return Ok(Value::Integer(INVALID));
            }
            if initial > maximum {
                return Ok(Value::Integer(INVALID));
            }
            let count = Count {
                tokens: initial,
                maximum,
                deleted: false,
            };
            let handle = state.insert(Entry {
                count: Mutex::new(count),
                wake: Condvar::new(),
            })?;
            args.write_memory(output, &handle.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )?;
    let state = semaphores.clone();
    registry.register(
        "libkernel",
        "4czppHBiriw",
        "sceKernelSignalSema",
        Arc::new(move |args| {
            let Some(entry) = state.find(args.integer(0).unwrap_or(0))? else {
                return Ok(Value::Integer(NO_SUCH));
            };
            let signal = signed(args, 1);
            let mut count = entry.lock()?;
            let Some(total) = count.tokens.checked_add(signal) else {
                return Ok(Value::Integer(INVALID));
            };
            if signal < 0 || total > count.maximum {
                return Ok(Value::Integer(INVALID));
            }
            count.tokens = total;
            entry.wake.notify_all();
            Ok(Value::Integer(0))
        }),
    )?;
    let state = semaphores.clone();
    registry.register(
        "libkernel",
        "R1Jvn8bSCW8",
        "sceKernelDeleteSema",
        Arc::new(move |args| {
            let handle = args.integer(0).unwrap_or(0);
            let Some(entry) = state.remove(handle)? else {
                return Ok(Value::Integer(NO_SUCH));
            };
            entry.lock()?.deleted = true;
            entry.wake.notify_all();
            Ok(Value::Integer(0))
        }),
    )?;
    for (nid, name, blocking) in [
        ("Zxa0VhQVTsk", "sceKernelWaitSema", true),
        ("12wOHk8ywb0", "sceKernelPollSema", false),
    ] {
        let (state, sync) = (semaphores.clone(), Arc::clone(&sync));
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| wait(args, &state, &sync, blocking, name)),
        )?;
    }
    Ok(())
}

fn wait(
    args: &dyn Args,
    semaphores: &Semaphores,
    sync: &State,
    blocking: bool,
    name: &'static str,
) -> Result<Value, RegistryError> {
    let Some(entry) = semaphores.find(args.integer(0).unwrap_or(0))? else {
        return Ok(Value::Integer(NO_SUCH));
    };
    let need = signed(args, 1);
    let timeout = Timeout::read(
        args,
        if blocking {
            args.integer(2).unwrap_or(0)
        } else {
            0
        },
    )?;
    let mut count = entry.lock()?;
    if need < 1 || need > count.maximum {
        return Ok(Value::Integer(INVALID));
    }
    let mut code = 0;
    while count.tokens < need {
        if count.deleted {
            code = ACCESS;
            break;
        }
        if !blocking {
            code = BUSY;
            break;
        }
        let (guard, late) = step(sync, &entry.wake, count, timeout.deadline(), name)?;
        count = guard;
        if late {
            code = TIMED_OUT;
            break;
        }
    }
    if code == 0 {
        count.tokens -= need;
    }
    timeout.write_remaining(args)?;
    Ok(Value::Integer(code))
}
