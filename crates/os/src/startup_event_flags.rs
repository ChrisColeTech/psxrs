//! Event flags: `sceKernelCreateEventFlag`, `...Delete`, `...Set`, `...Clear`, `...Wait`,
//! `...Poll`, `...Cancel`. A flag is a 64-bit pattern; a wait blocks until all (AND) or any (OR)
//! of its bits are set, then clears all bits, its bits or none; a single-waiter flag refuses a
//! second waiter (EPERM); a timed-out wait answers ETIMEDOUT and a poll EBUSY; cancel wakes every
//! waiter with ECANCELED and sets the pattern; delete wakes them with EACCES. Handles are this
//! runtime's ids, never host addresses.
//! reference-matched: shadPS4Plus `kernel/threads/event_flag.cpp:13-20` (attribute and mode bits),
//! `:31-110` (wait, timeout remainder, cancel and delete results, clear modes), `:113-150` (set,
//! clear `&=`, cancel), `:165-330` (EINVAL for a null handle output or name, an option parameter,
//! unknown attributes, a zero pattern or unknown mode; ENAMETOOLONG from 32 bytes; ESRCH).

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::startup_blocking::Handles;
use crate::startup_sync::State;
use crate::{Args, Registry, RegistryError, Value};

pub(crate) const NO_SUCH: u64 = 0x8002_0003;
pub(crate) const INVALID: u64 = 0x8002_0016;
const NAME_TOO_LONG: u64 = 0x8002_003f;
const NAME_LIMIT: usize = 32;
/// `ATTR_MULTI | ATTR_TH_PRIO`: the largest attribute value.
const ATTRIBUTE_LIMIT: u64 = 0x22;

pub(crate) struct Flag {
    pub(crate) bits: u64,
    pub(crate) multi: bool,
    pub(crate) waiters: u32,
    pub(crate) cancels: u64,
    pub(crate) deleted: bool,
}

pub(crate) struct Entry {
    flag: Mutex<Flag>,
    pub(crate) wake: Condvar,
}

impl Entry {
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Flag>, RegistryError> {
        self.flag
            .lock()
            .map_err(|_| RegistryError::new("event flags", "state", "lock poisoned"))
    }
}

pub(crate) type Flags = Handles<Entry>;
type Change = fn(&mut Flag, u64);

pub(crate) fn register(registry: &mut Registry, sync: State) -> Result<(), RegistryError> {
    let flags = Flags::default();
    let state = flags.clone();
    registry.register(
        "libkernel",
        "BpFoboUJoZU",
        "sceKernelCreateEventFlag",
        Arc::new(move |args| create(args, &state)),
    )?;
    let changes: [(&str, &str, Change); 3] = [
        ("IOnSvHzqu6A", "sceKernelSetEventFlag", |flag, bits| {
            flag.bits |= bits
        }),
        ("7uhBFWRAS60", "sceKernelClearEventFlag", |flag, bits| {
            flag.bits &= bits
        }),
        ("8mql9OcQnd4", "sceKernelDeleteEventFlag", |flag, _| {
            flag.deleted = true
        }),
    ];
    for (nid, name, change) in changes {
        let state = flags.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| {
                let handle = args.integer(0).unwrap_or(0);
                let Some(entry) = state.find(handle)? else {
                    return Ok(Value::Integer(NO_SUCH));
                };
                let mut flag = entry.lock()?;
                change(&mut flag, args.integer(1).unwrap_or(0));
                if flag.deleted {
                    state.remove(handle)?;
                }
                entry.wake.notify_all();
                Ok(Value::Integer(0))
            }),
        )?;
    }
    let state = flags.clone();
    registry.register(
        "libkernel",
        "PZku4ZrXJqg",
        "sceKernelCancelEventFlag",
        Arc::new(move |args| {
            let Some(entry) = state.find(args.integer(0).unwrap_or(0))? else {
                return Ok(Value::Integer(NO_SUCH));
            };
            let mut flag = entry.lock()?;
            let count = args.integer(2).unwrap_or(0);
            if count != 0 {
                args.write_memory(count, &flag.waiters.to_le_bytes())?;
            }
            flag.bits = args.integer(1).unwrap_or(0);
            flag.cancels += 1;
            entry.wake.notify_all();
            Ok(Value::Integer(0))
        }),
    )?;
    crate::startup_event_flag_wait::register(registry, &flags, &sync)
}

fn create(args: &dyn Args, flags: &Flags) -> Result<Value, RegistryError> {
    let (output, name) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    let attribute = args.integer(2).unwrap_or(0) & u64::from(u32::MAX);
    let option = args.integer(4).unwrap_or(0);
    let known = (attribute & 0xf) <= 2 && matches!(attribute & 0xf0, 0 | 0x10 | 0x20);
    if output == 0 || name == 0 || option != 0 || attribute > ATTRIBUTE_LIMIT || !known {
        return Ok(Value::Integer(INVALID));
    }
    let mut text = [0u8; NAME_LIMIT];
    args.read_memory(name, &mut text)?;
    if !text.contains(&0) {
        return Ok(Value::Integer(NAME_TOO_LONG));
    }
    let flag = Flag {
        bits: args.integer(3).unwrap_or(0),
        multi: attribute & 0xf0 == 0x20,
        waiters: 0,
        cancels: 0,
        deleted: false,
    };
    let handle = flags.insert(Entry {
        flag: Mutex::new(flag),
        wake: Condvar::new(),
    })?;
    args.write_memory(output, &handle.to_le_bytes())?;
    Ok(Value::Integer(0))
}
