//! The lift image's mutex protocol (docs/11 S7a), used only when `PSXRS_LIFT_MUTEX_IMAGE` is set
//! (G44: the word lost an owner in Neptunia; F6 replaces it). Then a continuing lift run answers
//! an uncontended `scePthreadMutexLock`/`Trylock`/`Timedlock`/`Unlock` inside the image, on a
//! lock word in the
//! mutex's own guest object, and calls the host only when it must wait, a condition wait
//! releases the mutex, or the mutex is destroyed. Which side holds the truth is in the word:
//!
//! - **image-managed** (bit 63 clear): owner thread id in bits 0-31 (0 free), depth in bits
//!   32-62. Only the image changes it, with atomic compare-and-swap; the host state of the mutex
//!   is free (owner 0, no waiters).
//! - **host-managed** (bit 63 set): the host's `MutexObject` is the truth. The image only reads
//!   the word, and the host writes it (it cannot compare-and-swap another process's memory, so
//!   it writes only while the image leaves the word alone).
//!
//! The image marks the word host-managed (keeping owner and depth) before every protocol call.
//! The host then adopts it: owner and depth from the word, the word set to bare bit 63. When the
//! host-managed mutex is free again with nobody waiting for it or in a condition wait on it, the
//! host writes the word back to 0, image-managed and free. A protocol call that finds the word
//! image-managed (another thread's call gave it back in between) answers `RETRY`, and the image
//! starts its fast path again. The calls without the protocol (the native backend, an image that
//! does not answer mutexes) never set bit 63, and the host state stays the only truth.
//!
//! The image trusts a mutex object only when it carries `SEAL ^ address` at `MAGIC_AT`, written
//! here when the host makes the mutex, with its type at `KIND_AT` (the guest's own `m_flags` at
//! +0x20 can gain flag bits). The three words sit past FreeBSD libthr's `pthread_mutex` fields.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::startup_attributes::read_pointer;
use crate::startup_sync::{Objects, State, objects};
use crate::{Args, Registry, RegistryError, Value};

pub(crate) const WORD_AT: u64 = 0x60;
pub(crate) const MAGIC_AT: u64 = 0x68;
pub(crate) const KIND_AT: u64 = 0x70;
/// "PSXRMTX!", so that a zeroed or foreign object never passes.
pub const SEAL: u64 = 0x5053_5852_4d54_5821;
pub(crate) const HOST: u64 = 1 << 63;
const OWNER_BITS: u64 = 0xffff_ffff;
const DEPTH_BITS: u64 = 0x7fff_ffff;
/// A protocol answer that is no result: the word was image-managed, so the image tries again.
pub const RETRY: u64 = u64::MAX;
pub const RUNTIME_LIBRARY: &str = crate::RUNTIME_LIBRARY;
/// The protocol calls, in the order the image numbers them: lock, trylock, timed lock, unlock,
/// destroy, condition wait, timed condition wait.
pub const PROTOCOL: [&str; 7] = [
    "mutex_lock",
    "mutex_trylock",
    "mutex_timedlock",
    "mutex_unlock",
    "mutex_destroy",
    "cond_wait",
    "cond_timedwait",
];

/// What the protocol adds to a host mutex.
#[derive(Default)]
pub(crate) struct ImageState {
    /// The host has adopted the word (it holds bit 63).
    pub(crate) managed: bool,
    /// Threads in a host wait for this mutex.
    pub(crate) waiters: u32,
    /// Threads in a condition wait that will take this mutex again.
    pub(crate) pinned: u32,
}

/// Marks a new mutex object as one the image may answer for.
pub(crate) fn seal(args: &dyn Args, address: u64, kind: u32) -> Result<(), RegistryError> {
    args.write_memory(address + MAGIC_AT, &(SEAL ^ address).to_le_bytes())?;
    args.write_memory(address + KIND_AT, &kind.to_le_bytes())
}

/// Before a protocol call uses `address`'s host state: true to go on (adopted, or not a mutex,
/// which the caller answers as it always does), false to answer `RETRY`.
pub(crate) fn adopt(
    args: &dyn Args,
    values: &mut Objects,
    address: u64,
) -> Result<bool, RegistryError> {
    let Some(object) = values.mutexes.get_mut(&address) else {
        return Ok(true);
    };
    if object.image.managed {
        return Ok(true);
    }
    let word = read_pointer(args, address + WORD_AT)?;
    if word & HOST == 0 {
        return Ok(false);
    }
    object.owner = word & OWNER_BITS;
    object.depth = ((word >> 32) & DEPTH_BITS) as u32;
    object.image.managed = true;
    args.write_memory(address + WORD_AT, &HOST.to_le_bytes())?;
    Ok(true)
}

/// Gives a host-managed mutex back to the image when it is free and nobody waits on it.
pub(crate) fn release_if_idle(
    args: &dyn Args,
    values: &mut Objects,
    address: u64,
) -> Result<(), RegistryError> {
    let Some(object) = values.mutexes.get_mut(&address) else {
        return Ok(());
    };
    let image = &mut object.image;
    if image.managed && object.owner == 0 && image.waiters == 0 && image.pinned == 0 {
        image.managed = false;
        args.write_memory(address + WORD_AT, &0u64.to_le_bytes())?;
    }
    Ok(())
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
        let held = object.map(|o| (o.owner, o.depth, o.image.managed, o.image.waiters));
        let mutex = format!("mutex {address:#x} thread {thread} held {held:?}");
        eprintln!("os: mutex unlock refused {code:#x}: {mutex}");
    }
    code
}

/// The protocol calls, under the runtime's library: the same work as the console's names, with
/// adoption first and the hand-back after.
pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    use super::Patience;
    let calls: [(usize, super::Call); 5] = [
        (0, super::Call::Lock(Patience::Forever)),
        (1, super::Call::Lock(Patience::None)),
        (2, super::Call::Lock(Patience::Microseconds)),
        (3, super::Call::Unlock),
        (4, super::Call::Destroy),
    ];
    for (index, call) in calls {
        let state = Arc::clone(state);
        let name = PROTOCOL[index];
        registry.register(
            RUNTIME_LIBRARY,
            name,
            name,
            Arc::new(move |args| super::run(args, &state, name, call, true)),
        )?;
    }
    for (index, timed) in [(5, false), (6, true)] {
        let state = Arc::clone(state);
        let name = PROTOCOL[index];
        registry.register(
            RUNTIME_LIBRARY,
            name,
            name,
            Arc::new(move |args| crate::startup_cond_wait::wait_call(args, &state, timed, true)),
        )?;
    }
    Ok(())
}

/// `scePthreadMutexDestroy`: refused while held; the slot goes back to the arena and the handle
/// reads destroyed.
pub(crate) fn destroy(
    args: &dyn Args,
    state: &State,
    protocol: bool,
) -> Result<Value, RegistryError> {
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
    if protocol && !adopt(args, &mut values, address)? {
        return Ok(Value::Integer(RETRY));
    }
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
