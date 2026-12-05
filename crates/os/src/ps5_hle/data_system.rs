//! `libSceNpUniversalDataSystem`: the events a title reports about its play. A title makes a
//! context for its user, registers it, builds events out of named properties and posts them. A
//! signed-out, offline console sends nothing, but contexts, events and property objects are real
//! objects with the library's checks. Posting checks the context and the event and keeps nothing:
//! no call reads a posted event back.
//!
//! Posting `_UnlockTrophy` unlocks a trophy through the trophy service; PS5 trophies are not
//! built, so that event fails by name after its own checks.
//!
//! reference-matched: rps5e `ps5hle/np_uds.rs:30-36` (codes), `:148-196` (contexts: at most 8;
//! options must be 0; a negative user is refused), `:316-336` (an event's properties are a copy
//! of the object given, with a handle to them on request), `:364-391` (the checks of a post),
//! `:581-640` (service handles carry no state: each is 1; aborting one is 0), `:695-735`
//! (argument order). The property setters are `setters.rs`'s.

mod events;
mod setters;

use std::sync::{Arc, Mutex};

use events::{Events, INVALID_ARGUMENT};

use crate::startup_files::read_path;
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceNpUniversalDataSystem";
const HANDLE: u32 = 1;

type Function = fn(&dyn Args, &mut Events) -> Result<u64, RegistryError>;

const FUNCTIONS: [(&str, &str, usize, Function); 14] = [
    (
        "sjaobBgqeB4",
        "sceNpUniversalDataSystemInitialize",
        1,
        |args, _| {
            Ok(if value(args, 0) == 0 {
                INVALID_ARGUMENT
            } else {
                0
            })
        },
    ),
    (
        "47UAEuQl+iI",
        "sceNpUniversalDataSystemTerminate",
        0,
        |_, _| Ok(0),
    ),
    (
        "5zBnau1uIEo",
        "sceNpUniversalDataSystemCreateContext",
        4,
        create_context,
    ),
    (
        "wB7IWzGp2v0",
        "sceNpUniversalDataSystemDestroyContext",
        1,
        |args, events| Ok(events.destroy_context(value(args, 0) as u32)),
    ),
    (
        "hT0IAEvN+M0",
        "sceNpUniversalDataSystemCreateHandle",
        1,
        |args, _| write(args, value(args, 0), &HANDLE.to_le_bytes()),
    ),
    (
        "AUIHb7jUX3I",
        "sceNpUniversalDataSystemDestroyHandle",
        1,
        |_, _| Ok(0),
    ),
    (
        "tpFJ8LIKvPw",
        "sceNpUniversalDataSystemRegisterContext",
        3,
        |args, events| Ok(events.register_context(value(args, 0) as u32, value(args, 2))),
    ),
    (
        "p+GcLqwpL9M",
        "sceNpUniversalDataSystemCreateEvent",
        4,
        create_event,
    ),
    (
        "wG+84pnNIuo",
        "sceNpUniversalDataSystemDestroyEvent",
        1,
        |args, events| Ok(events.destroy_event(value(args, 0))),
    ),
    (
        "YE4dbtbz6OE",
        "sceNpUniversalDataSystemEventPropertyObjectSetInt32",
        3,
        setters::set_int32,
    ),
    (
        "lbPlT4+QVcE",
        "sceNpUniversalDataSystemEventPropertyObjectSetFloat32",
        2,
        setters::set_float32,
    ),
    (
        "MfDb+4Nln64",
        "sceNpUniversalDataSystemEventPropertyObjectSetString",
        3,
        setters::set_string,
    ),
    // Handles carry no state and nothing is ever in flight on one: there is nothing to abort.
    (
        "jZCqWFgMehE",
        "sceNpUniversalDataSystemAbortHandle",
        1,
        |_, _| Ok(0),
    ),
    (
        "CzkKf7ahIyU",
        "sceNpUniversalDataSystemPostEvent",
        4,
        |args, events| events.post(value(args, 0) as u32, value(args, 2)),
    ),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let events = Arc::new(Mutex::new(Events::default()));
    for (nid, name, arity, function) in FUNCTIONS {
        let events = Arc::clone(&events);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            arity,
            Arc::new(move |args| {
                let mut events = events
                    .lock()
                    .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))?;
                function(args, &mut events).map(Value::Integer)
            }),
        )?;
    }
    Ok(())
}

fn value(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// Writes an output, or answers the argument error when it has no place to go.
fn write(args: &dyn Args, address: u64, bytes: &[u8]) -> Result<u64, RegistryError> {
    let written = address != 0 && args.write_memory(address, bytes).is_ok();
    Ok(if written { 0 } else { INVALID_ARGUMENT })
}

/// `(int *context, user, service label, options)`.
fn create_context(args: &dyn Args, events: &mut Events) -> Result<u64, RegistryError> {
    let output = value(args, 0);
    if output == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    match events.create_context(value(args, 1) as i32, value(args, 3)) {
        Ok(context) => write(args, output, &context.to_le_bytes()),
        Err(code) => Ok(code),
    }
}

/// `(const char *name, const object *properties, event **event, object **own properties)`.
fn create_event(args: &dyn Args, events: &mut Events) -> Result<u64, RegistryError> {
    const NAME: &str = "sceNpUniversalDataSystemCreateEvent";
    let (name, output, object) = (value(args, 0), value(args, 2), value(args, 3));
    if name == 0 || output == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let name = read_path(args, name, NAME)?;
    let Some((event, properties)) = events.create_event(name, value(args, 1), object != 0) else {
        return Ok(INVALID_ARGUMENT);
    };
    if object != 0 {
        args.write_memory(object, &properties.to_le_bytes())?;
    }
    write(args, output, &event.to_le_bytes())
}
