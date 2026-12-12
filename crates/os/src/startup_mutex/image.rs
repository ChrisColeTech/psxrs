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

use std::sync::atomic::{AtomicBool, Ordering};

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
/// Whether the first unlock a title's own relock left over has been said.
static LEFT_OVER_SAID: AtomicBool = AtomicBool::new(false);

/// An unlock by a thread that doesn't hold the mutex: INVALID for no mutex, else NOT_PERMITTED.
/// One that the thread's own relock left over is the title's doing and the console's answer
/// (`object.rs`), said once a process. Any other is reported with what the host holds for it
/// (G44), the first `REFUSALS_SHOWN` of a run.
pub(crate) fn refused(state: &State, values: &mut Objects, address: u64, thread: u64) -> u64 {
    let Some(object) = values.mutexes.get_mut(&address) else {
        report(state, super::INVALID, address, thread, None);
        return super::INVALID;
    };
    if object.left_over(thread) {
        if !LEFT_OVER_SAID.swap(true, Ordering::Relaxed) {
            eprintln!(
                "os: mutex {address:#x}: thread {thread} unlocks it once more than it holds \
                 it, after its relock was answered EDEADLK; each is answered EPERM, as the \
                 console answers (said once)"
            );
        }
        return super::NOT_PERMITTED;
    }
    let held = Some((object.owner, object.depth));
    report(state, super::NOT_PERMITTED, address, thread, held);
    super::NOT_PERMITTED
}

fn report(state: &State, code: u64, address: u64, thread: u64, held: Option<(u64, u32)>) {
    if state.refusals.fetch_add(1, Ordering::Relaxed) < REFUSALS_SHOWN {
        let mutex = format!("mutex {address:#x} thread {thread} held {held:?}");
        eprintln!("os: mutex unlock refused {code:#x}: {mutex}");
    }
}

fn traced() -> Option<u64> {
    let text = std::env::var("PSXRS_DIAG_MUTEX").ok()?;
    u64::from_str_radix(text.trim_start_matches("0x"), 16).ok()
}

/// The traced mutex's making: which call made it, and its type.
pub(crate) fn made(args: &dyn Args, address: u64, kind: u32, name: &str) {
    if traced() == Some(address) {
        let thread = crate::startup_sync::current_thread(args).unwrap_or(0);
        let words: Vec<String> = (0..4)
            .filter_map(|i| args.integer(i))
            .map(|v| format!("{v:#x}"))
            .collect();
        eprintln!(
            "diag mutex {address:#x} made by {name} kind {kind} thread {thread} args {words:?}"
        );
    }
}

/// **Diagnostic, opt-in.** With `PSXRS_DIAG_MUTEX=<hex>` (a mutex object's address) every call
/// on that mutex prints its name, the calling thread and the answer.
pub(crate) fn trace(args: &dyn Args, name: &str, answer: &Result<Value, RegistryError>) {
    let Some(watched) = traced() else {
        return;
    };
    let handle = args.integer(0).unwrap_or(0);
    if handle == 0 || read_pointer(args, handle).ok() != Some(watched) {
        return;
    }
    let thread = crate::startup_sync::current_thread(args).unwrap_or(0);
    let answer = match answer {
        Ok(Value::Integer(code)) => format!("{code:#x}"),
        other => format!("{other:?}"),
    };
    let host = std::thread::current().id();
    let tls = args.thread_pointer().unwrap_or(0);
    eprintln!("diag mutex {watched:#x} {name} thread {thread} {host:?} fs {tls:#x} -> {answer}");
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
