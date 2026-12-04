//! A mutex's guest object as the lift image's F6 code reads it (docs/waves/RUNTIME-LANE.md, F6;
//! the image side is `crates/build/src/lift/runner_transport_c/sync.rs`). A continuing, untraced
//! lift run keeps every mutex's state in the object's own words: the owner and a contended bit at
//! `WORD_AT`, the depth beside the type. The host only makes the object (a zeroed slot, sealed
//! here) and destroys it; the image's run never asks os's `MutexObject`s, which serve the traced
//! runs and the native backend. S7a's hand-back protocol, whose second record lost an owner in
//! G44, is gone.
//!
//! The image trusts a mutex object only when it carries `SEAL ^ address` at `MAGIC_AT`, with its
//! type at `KIND_AT` (the guest's own `m_flags` at +0x20 can gain flag bits). The words sit past
//! FreeBSD libthr's `pthread_mutex` fields.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::startup_attributes::read_pointer;
use crate::startup_sync::{Objects, State, objects};
use crate::{Args, RegistryError, Value};

pub const WORD_AT: u64 = 0x60;
pub(crate) const MAGIC_AT: u64 = 0x68;
pub(crate) const KIND_AT: u64 = 0x70;
/// "PSXRMTX!", so that a zeroed or foreign object never passes.
pub const SEAL: u64 = 0x5053_5852_4d54_5821;
pub const RUNTIME_LIBRARY: &str = crate::RUNTIME_LIBRARY;

/// Marks a new mutex object as one the image may answer for.
pub(crate) fn seal(args: &dyn Args, address: u64, kind: u32) -> Result<(), RegistryError> {
    args.write_memory(address + MAGIC_AT, &(SEAL ^ address).to_le_bytes())?;
    args.write_memory(address + KIND_AT, &kind.to_le_bytes())
}

/// How many refused unlocks are reported (G44: a title asserts on one).
const REFUSALS_SHOWN: u32 = 32;
static REFUSALS: AtomicU32 = AtomicU32::new(0);

/// An unlock by a thread that doesn't hold the mutex: INVALID for no mutex, else NOT_PERMITTED,
/// reported with what the host holds for it (G44).
pub(crate) fn refused(values: &Objects, address: u64, thread: u64) -> u64 {
    let object = values.mutexes.get(&address);
    let code = object.map_or(super::INVALID, |_| super::NOT_PERMITTED);
    if REFUSALS.fetch_add(1, Ordering::Relaxed) < REFUSALS_SHOWN {
        let held = object.map(|o| (o.owner, o.depth));
        let mutex = format!("mutex {address:#x} thread {thread} held {held:?}");
        eprintln!("os: mutex unlock refused {code:#x}: {mutex}");
    }
    code
}

/// `scePthreadMutexDestroy`: refused while held; the slot goes back to the arena and the handle
/// reads destroyed. (In an F6 run the image refuses a held mutex itself before it gets here.)
pub(crate) fn destroy(args: &dyn Args, state: &State) -> Result<Value, RegistryError> {
    const INVALID: u64 = 0x8002_0016;
    const BUSY: u64 = 0x8002_0010;
    let pointer = args.integer(0).unwrap_or(0);
    if pointer == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let address = read_pointer(args, pointer)?;
    if address == super::STATIC_DEFAULT || address == super::STATIC_ADAPTIVE {
        return Ok(Value::Integer(0));
    }
    let mut values = objects(state, "scePthreadMutexDestroy")?;
    match values.mutexes.get(&address) {
        None => return Ok(Value::Integer(INVALID)),
        Some(object) if object.owner != 0 => return Ok(Value::Integer(BUSY)),
        Some(_) => {}
    }
    values.mutexes.remove(&address);
    args.write_memory(address + MAGIC_AT, &0u64.to_le_bytes())?;
    state.memory.release(address, "scePthreadMutexDestroy")?;
    args.write_memory(pointer, &super::DESTROYED.to_le_bytes())?;
    Ok(Value::Integer(0))
}
