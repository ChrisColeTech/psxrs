//! `sceKernelSyncOnAddressWait(address, expected, SceKernelUseconds *timeout, name)` and
//! `sceKernelSyncOnAddressWake(address, count)`: the PS5's futex-style wait on a 32-bit guest
//! word. `...Wait32` is the same call, and `...Wait64` compares (and must be aligned to) 64 bits;
//! reference-matched: rps5e `sync_on_address.rs:120-124,186-227,435-436`.
//!
//! A wait returns 0 at once when the word differs from `expected`; otherwise the caller sleeps
//! until a wake names its word, the word is seen changed (a store without a wake also releases
//! it: the word is looked at again every step), or the timeout runs out: ETIMEDOUT
//! (`0x8002003c`) when the word still equals `expected`, else 0. A null or unaligned address is
//! EINVAL, an unreadable one EFAULT. A wake releases up to `count` sleepers on the word, oldest
//! first (`INT_MAX`: all); a null address or a negative count is EINVAL, a count of 0 succeeds
//! without waking.
//! reference-matched: rps5e `ps5hle/sync/sync_on_address.rs:132-214,231-234` (checks, results,
//! the re-look between sleeps) and `sync/mod.rs:127-133` (codes). The reference sleeps on the
//! host's own wait-on-address over guest memory; here the HLE has no direct view of the lift
//! backend's memory, so the sleepers are a queue per word in this state.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

use crate::startup_blocking::{Timeout, step};
use crate::startup_sync::State;
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libkernel";
const WAIT: &str = "sceKernelSyncOnAddressWait";
const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const TIMED_OUT: u64 = 0x8002_003c;
const WAKE_ALL: i32 = i32::MAX;

#[derive(Default)]
struct Sleepers {
    last: u64,
    /// The waiting tokens per word, oldest first.
    parked: BTreeMap<u64, VecDeque<u64>>,
    released: BTreeSet<u64>,
}

impl Sleepers {
    fn leave(&mut self, address: u64, token: u64) {
        if let Some(queue) = self.parked.get_mut(&address) {
            queue.retain(|parked| *parked != token);
            if queue.is_empty() {
                self.parked.remove(&address);
            }
        }
    }
}

#[derive(Default)]
struct Words {
    sleepers: Mutex<Sleepers>,
    wake: Condvar,
}

pub(crate) fn register(registry: &mut Registry, sync: State) -> Result<(), RegistryError> {
    let words = Arc::new(Words::default());
    for (nid, name, size) in [
        ("Hc4CaR6JBL0", WAIT, 4),
        ("B2n8aDorSH4", "sceKernelSyncOnAddressWait32", 4),
        ("PZQhiiLXRFs", "sceKernelSyncOnAddressWait64", 8),
    ] {
        let (waiting, sync) = (Arc::clone(&words), Arc::clone(&sync));
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            4,
            Arc::new(move |args| wait(args, &waiting, &sync, size).map(Value::Integer)),
        )?;
    }
    registry.register_with_arity(
        LIBRARY,
        "q2y-wDIVWZA",
        "sceKernelSyncOnAddressWake",
        2,
        Arc::new(move |args| wake(args, &words).map(Value::Integer)),
    )
}

fn poisoned() -> RegistryError {
    RegistryError::new(WAIT, "state", "lock poisoned")
}

/// The word of `size` (4 or 8) bytes at `address`, or None when it cannot be read.
fn word(args: &dyn Args, address: u64, size: usize) -> Option<u64> {
    let mut bytes = [0u8; 8];
    args.read_memory(address, &mut bytes[..size]).ok()?;
    Some(u64::from_le_bytes(bytes))
}

fn wait(args: &dyn Args, words: &Words, sync: &State, size: usize) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let comparand = args.integer(1).unwrap_or(0);
    let expected = match size {
        8 => comparand,
        _ => u64::from(comparand as u32),
    };
    if address == 0 || !address.is_multiple_of(size as u64) {
        return Ok(INVALID);
    }
    let Ok(timeout) = Timeout::read(args, args.integer(2).unwrap_or(0)) else {
        return Ok(FAULT);
    };
    let mut sleepers = words.sleepers.lock().map_err(|_| poisoned())?;
    match word(args, address, size) {
        None => return Ok(FAULT),
        Some(value) if value != expected => return Ok(0),
        Some(_) => {}
    }
    sleepers.last += 1;
    let token = sleepers.last;
    sleepers.parked.entry(address).or_default().push_back(token);
    loop {
        let stepped = step(sync, &words.wake, sleepers, timeout.deadline(), WAIT);
        let (guard, expired) = match stepped {
            Ok(result) => result,
            Err(error) => {
                if let Ok(mut sleepers) = words.sleepers.lock() {
                    sleepers.leave(address, token);
                }
                return Err(error);
            }
        };
        sleepers = guard;
        if sleepers.released.remove(&token) {
            return Ok(0);
        }
        let changed = word(args, address, size) != Some(expected);
        if changed || expired {
            sleepers.leave(address, token);
            return Ok(if changed { 0 } else { TIMED_OUT });
        }
    }
}

fn wake(args: &dyn Args, words: &Words) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let count = args.integer(1).unwrap_or(0) as i32;
    if address == 0 || count < 0 {
        return Ok(INVALID);
    }
    let address = address & !3;
    let mut sleepers = words.sleepers.lock().map_err(|_| poisoned())?;
    let mut left = count;
    while left > 0 {
        let token = sleepers
            .parked
            .get_mut(&address)
            .and_then(VecDeque::pop_front);
        let Some(token) = token else {
            break;
        };
        sleepers.released.insert(token);
        if count != WAKE_ALL {
            left -= 1;
        }
    }
    if sleepers
        .parked
        .get(&address)
        .is_some_and(VecDeque::is_empty)
    {
        sleepers.parked.remove(&address);
    }
    drop(sleepers);
    words.wake.notify_all();
    Ok(0)
}
