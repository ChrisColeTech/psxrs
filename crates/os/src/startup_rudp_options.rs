//! libSceRudp's per-context options and status: options 1 to 19 are four-byte values kept
//! per context and read back; a context's status is an idle context's, all counters zero.
//!
//! reference-matched: rps5e `ps5hle/src/rudp.rs:421-458` (the checks in order: context,
//! option id, a four-byte value; every id is stored, 12 to 14 have no readable value),
//! `:473-486` (status: at most 0x1000 bytes cleared; a null output or a size of 0 writes
//! nothing).

use std::sync::Arc;

use crate::startup_rudp::{INVALID_ARGUMENT, LIB, Shared, lock};
use crate::{Args, Registry, RegistryError, Value};

const INVALID_OPTION: u64 = 0x8077_0005;
const OPTIONS: std::ops::RangeInclusive<u32> = 1..=19;
const UNREADABLE: std::ops::RangeInclusive<u32> = 12..=14;
const VALUE_BYTES: u64 = 4;
const STATUS_LIMIT: usize = 0x1000;

/// Sets (`write` false) or reads back (`write` true: the guest's value is written) one
/// option of a context.
fn option(args: &dyn Args, rudp: &Shared, write: bool) -> u64 {
    let context = args.integer(0).unwrap_or(0);
    let id = args.integer(1).unwrap_or(0) as u32;
    let value = args.integer(2).unwrap_or(0);
    let length = args.integer(3).unwrap_or(0) as u32;
    let mut rudp = lock(rudp);
    let refused = rudp.check(context);
    if refused != 0 {
        return refused;
    }
    if !OPTIONS.contains(&id) {
        return INVALID_OPTION;
    }
    if value == 0 || u64::from(length) != VALUE_BYTES {
        return INVALID_ARGUMENT;
    }
    let Some(options) = rudp.contexts.get_mut(&(context as u32)) else {
        return crate::startup_rudp::INVALID_CONTEXT_ID;
    };
    if write {
        let stored = options.get(&id).filter(|_| !UNREADABLE.contains(&id));
        let Some(stored) = stored else {
            return INVALID_OPTION;
        };
        match args.write_memory(value, &stored.to_le_bytes()) {
            Ok(()) => 0,
            Err(_) => INVALID_ARGUMENT,
        }
    } else {
        let mut raw = [0u8; VALUE_BYTES as usize];
        if args.read_memory(value, &mut raw).is_err() {
            return INVALID_ARGUMENT;
        }
        options.insert(id, u32::from_le_bytes(raw));
        0
    }
}

pub(crate) fn register(registry: &mut Registry, rudp: Shared) -> Result<(), RegistryError> {
    for (nid, name, write) in [
        ("0yzYdZf0IwE", "sceRudpSetOption", false),
        ("mCQIhSmCP6o", "sceRudpGetOption", true),
    ] {
        let shared = Arc::clone(&rudp);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            4,
            Arc::new(move |args| Ok(Value::Integer(option(args, &shared, write)))),
        )?;
    }
    registry.register_with_arity(
        LIB,
        "wIJsiqY+BMk",
        "sceRudpGetContextStatus",
        3,
        Arc::new(move |args| {
            let output = args.integer(1).unwrap_or(0);
            let size = args.integer(2).unwrap_or(0) as u32 as usize;
            let refused = lock(&rudp).check(args.integer(0).unwrap_or(0));
            if refused != 0 || output == 0 || size == 0 {
                return Ok(Value::Integer(refused));
            }
            let cleared = args.write_memory(output, &vec![0u8; size.min(STATUS_LIMIT)]);
            Ok(Value::Integer(if cleared.is_ok() {
                0
            } else {
                INVALID_ARGUMENT
            }))
        }),
    )
}
