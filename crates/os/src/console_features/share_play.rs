//! libSceSharePlay, the console's Share Play (a friend watching or playing over the network).
//! psxrs has no Share Play session, so the library keeps only whether it is initialized: the
//! prohibition a title sets is checked and has nothing to act on.
//!
//! reference-matched: AnyPS5 `libSceSharePlay/Export.cpp:11-32, 113-118` (the codes; a given
//! heap of at least 0x1800 bytes; a second `Initialize` ALREADY_INITIALIZED; `Terminate` and
//! `SetProhibition` NOT_INITIALIZED without one; a mode of 0 to 2), rps5e
//! `ps5hle/src/share.rs:115-138` (the same, but it also refuses a null heap's size of 0;
//! AnyPS5 takes a null heap with any size, and so does psxrs).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceSharePlay";
const INVALID_ARGS: u64 = 0x810e_0001;
const ALREADY_INITIALIZED: u64 = 0x810e_0003;
const NOT_INITIALIZED: u64 = 0x810e_0004;
const MINIMUM_HEAP: u64 = 0x1800;

type Call = fn(&AtomicBool, &dyn Args) -> u64;

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// `sceSharePlayInitialize(heap, heapSize)`.
fn initialize(open: &AtomicBool, args: &dyn Args) -> u64 {
    if open.load(Ordering::Acquire) {
        return ALREADY_INITIALIZED;
    }
    if arg(args, 0) != 0 && arg(args, 1) < MINIMUM_HEAP {
        return INVALID_ARGS;
    }
    match open.swap(true, Ordering::AcqRel) {
        true => ALREADY_INITIALIZED,
        false => 0,
    }
}

fn terminate(open: &AtomicBool, _: &dyn Args) -> u64 {
    match open.swap(false, Ordering::AcqRel) {
        true => 0,
        false => NOT_INITIALIZED,
    }
}

/// `sceSharePlaySetProhibition(mode)`.
fn set_prohibition(open: &AtomicBool, args: &dyn Args) -> u64 {
    if !open.load(Ordering::Acquire) {
        return NOT_INITIALIZED;
    }
    match arg(args, 0) as i32 {
        0..=2 => 0,
        _ => INVALID_ARGS,
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let open = Arc::new(AtomicBool::new(false));
    let rows: [(&str, &str, Call); 3] = [
        ("isruqthpYcw", "sceSharePlayInitialize", initialize),
        ("UaLjloJinow", "sceSharePlayTerminate", terminate),
        ("co2NCj--pnc", "sceSharePlaySetProhibition", set_prohibition),
    ];
    for (nid, name, call) in rows {
        let open = Arc::clone(&open);
        registry.register(
            LIBRARY,
            nid,
            name,
            Arc::new(move |args| Ok(Value::Integer(call(&open, args)))),
        )?;
    }
    Ok(())
}
