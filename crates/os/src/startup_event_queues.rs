//! Event queues with user events: `sceKernelCreateEqueue`, `...DeleteEqueue`, `...WaitEqueue`,
//! `...AddUserEvent`, `...AddUserEventEdge`, `...TriggerUserEvent`, `...DeleteUserEvent`, and the
//! readers `sceKernelGetEventId`, `...GetEventFilter`, `...GetEventUserData` over a guest
//! `SceKernelEvent` (ident u64, filter s16, flags u16, fflags u32, data u64, udata u64: 32 bytes).
//! A triggered event is delivered once per trigger (an edge event, `EV_CLEAR`, also clears its
//! data); a wait with a zero timeout polls, a timed wait that delivers nothing is ETIMEDOUT, and
//! deleting a queue wakes its waiters with EBADF. Only user events are added here: the GPU and
//! timer filters belong to their own families. Handles are this runtime's ids.
//! reference-matched: shadPS4Plus `kernel/equeue.cpp:100-187` (poll on a zero timeout, delivery
//! resets the trigger, `EV_CLEAR`), `:245-303` (EINVAL for a null queue output or name,
//! ENAMETOOLONG past 32 bytes, EBADF, EFAULT for a null event list, EINVAL and `*out = 0` for
//! num < 1, ETIMEDOUT when nothing is delivered), `:419-484` (user events: ident, filter User,
//! `EV_ADD` or `EV_ADD | EV_CLEAR`; ENOENT for an unknown event), `equeue.h` (event layout,
//! filter -11, flags 1 and 0x20).

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::startup_blocking::Handles;
use crate::startup_sync::State;
use crate::{Args, Registry, RegistryError, Value};

pub(crate) const BAD_HANDLE: u64 = 0x8002_0009;
const NO_ENTRY: u64 = 0x8002_0002;
const INVALID: u64 = 0x8002_0016;
const NAME_TOO_LONG: u64 = 0x8002_003f;
const NAME_LIMIT: usize = 33;
const FLAG_ADD: u16 = 0x1;
pub(crate) const FLAG_CLEAR: u16 = 0x20;

#[derive(Default)]
pub(crate) struct Pending {
    /// (ident, flags, data, udata, triggered), user events only.
    pub(crate) events: Vec<(u64, u16, u64, u64, bool)>,
    /// Events other families raise (`event_queue_system.rs`).
    pub(crate) system: Vec<crate::event_queue_system::SystemEvent>,
    pub(crate) deleted: bool,
}

#[derive(Default)]
pub(crate) struct Queue {
    pending: Mutex<Pending>,
    pub(crate) wake: Condvar,
}

impl Queue {
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Pending>, RegistryError> {
        self.pending.lock().map_err(|_| poisoned())
    }
}

pub(crate) type Queues = Handles<Queue>;

fn poisoned() -> RegistryError {
    RegistryError::new("event queues", "state", "lock poisoned")
}

type UserChange = fn(&mut Pending, u64, u64) -> bool;

pub(crate) fn register(registry: &mut Registry, sync: State) -> Result<Queues, RegistryError> {
    let queues = Queues::default();
    let state = queues.clone();
    registry.register(
        "libkernel",
        "D0OdFMjp46I",
        "sceKernelCreateEqueue",
        Arc::new(move |args| create(args, &state)),
    )?;
    let state = queues.clone();
    registry.register(
        "libkernel",
        "jpFjmgAC5AE",
        "sceKernelDeleteEqueue",
        Arc::new(move |args| {
            let handle = args.integer(0).unwrap_or(0);
            let Some(queue) = state.remove(handle)? else {
                return Ok(Value::Integer(BAD_HANDLE));
            };
            queue.lock()?.deleted = true;
            queue.wake.notify_all();
            Ok(Value::Integer(0))
        }),
    )?;
    let changes: [(&str, &str, UserChange); 4] = [
        ("4R6-OvI2cEA", "sceKernelAddUserEvent", |p, id, _| {
            add(p, id, FLAG_ADD)
        }),
        ("WDszmSbWuDk", "sceKernelAddUserEventEdge", |p, id, _| {
            add(p, id, FLAG_ADD | FLAG_CLEAR)
        }),
        (
            "F6e0kwo4cnk",
            "sceKernelTriggerUserEvent",
            |p, id, udata| {
                let found = p.events.iter_mut().find(|event| event.0 == id);
                found
                    .map(|event| (event.3, event.4) = (udata, true))
                    .is_some()
            },
        ),
        ("LJDwdSNTnDg", "sceKernelDeleteUserEvent", |p, id, _| {
            let before = p.events.len();
            p.events.retain(|event| event.0 != id);
            p.events.len() != before
        }),
    ];
    for (nid, name, change) in changes {
        let state = queues.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| {
                let Some(queue) = state.find(args.integer(0).unwrap_or(0))? else {
                    return Ok(Value::Integer(BAD_HANDLE));
                };
                let id = u64::from(args.integer(1).unwrap_or(0) as u32);
                let found = change(&mut *queue.lock()?, id, args.integer(2).unwrap_or(0));
                queue.wake.notify_all();
                Ok(Value::Integer(if found { 0 } else { NO_ENTRY }))
            }),
        )?;
    }
    crate::startup_event_queue_wait::register(registry, &queues, &sync)?;
    crate::startup_event_readers::register(registry)?;
    Ok(queues)
}

/// Adds a user event; adding an existing ident keeps one event with the new flags.
fn add(pending: &mut Pending, id: u64, flags: u16) -> bool {
    pending.events.retain(|event| event.0 != id);
    pending.events.push((id, flags, 0, 0, false));
    true
}

fn create(args: &dyn Args, queues: &Queues) -> Result<Value, RegistryError> {
    let (output, name) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if output == 0 || name == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let mut text = [0u8; NAME_LIMIT];
    args.read_memory(name, &mut text)?;
    if !text.contains(&0) {
        return Ok(Value::Integer(NAME_TOO_LONG));
    }
    let handle = queues.insert(Queue::default())?;
    args.write_memory(output, &handle.to_le_bytes())?;
    Ok(Value::Integer(0))
}
