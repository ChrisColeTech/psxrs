//! POSIX unnamed semaphores: `sem_init(sem, shared, value)`, `sem_wait`, `sem_post` and
//! `sem_destroy`. A semaphore is known by the address of its 16-byte `sem_t`. A failure is -1
//! with the thread's errno: EINVAL for a null or never-initialized semaphore or a value above
//! `SEM_VALUE_MAX`, EOVERFLOW for a post at that maximum. The state is mirrored into the `sem_t`
//! (magic `0x09fa`, whether anyone waits at 4, the count at 8, the shared flag at 12); destroying
//! one clears it. Initializing an initialized semaphore starts a new one.
//! reference-matched: rps5e `ps5hle/sync/sema.rs:440-600,614-680` (checks, errors, the mirrored
//! layout). Not carried: thread cancellation, which this runtime does not have.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::startup_blocking::step;
use crate::startup_sync::State;
use crate::startup_time_zone::minus_one;
use crate::{Args, Registry, RegistryError, Value};

const INVALID: u64 = 22;
const OVERFLOW: u64 = 84;
const MAXIMUM: u32 = 0x7fff_ffff;
const MAGIC: u32 = 0x09fa;
const BYTES: usize = 16;

#[derive(Default)]
struct Count {
    tokens: u32,
    waiters: u32,
}

#[derive(Default)]
struct Semaphore {
    count: Mutex<Count>,
    wake: Condvar,
}

impl Semaphore {
    fn lock(&self) -> Result<MutexGuard<'_, Count>, RegistryError> {
        self.count.lock().map_err(|_| poisoned())
    }
}

type Semaphores = Mutex<BTreeMap<u64, Arc<Semaphore>>>;
type Function = fn(&dyn Args, &Semaphores, &State) -> Result<u64, RegistryError>;

const FUNCTIONS: [(&str, &str, usize, Function); 4] = [
    ("pDuPEf3m4fI", "sem_init", 3, init),
    ("YCV5dGGBcCo", "sem_wait", 1, wait),
    ("IKP8typ0QUk", "sem_post", 1, post),
    ("cDW233RAwWo", "sem_destroy", 1, destroy),
];

fn poisoned() -> RegistryError {
    RegistryError::new("POSIX semaphores", "state", "lock poisoned")
}

pub(super) fn register(registry: &mut Registry, sync: &State) -> Result<(), RegistryError> {
    let semaphores = Arc::new(Semaphores::default());
    for (nid, name, arity, function) in FUNCTIONS {
        for library in ["libkernel", "libScePosix"] {
            let (semaphores, sync) = (Arc::clone(&semaphores), Arc::clone(sync));
            registry.register_with_arity(
                library,
                nid,
                name,
                arity,
                Arc::new(move |args| match function(args, &semaphores, &sync)? {
                    0 => Ok(Value::Integer(0)),
                    errno => minus_one(args, errno),
                }),
            )?;
        }
    }
    Ok(())
}

fn find(args: &dyn Args, semaphores: &Semaphores) -> Result<Option<Arc<Semaphore>>, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let semaphores = semaphores.lock().map_err(|_| poisoned())?;
    Ok(semaphores.get(&address).cloned())
}

/// Writes the waiting flag and the count into the caller's `sem_t`.
fn mirror(args: &dyn Args, count: &Count) -> Result<(), RegistryError> {
    let mut bytes = [0u8; 8];
    bytes[..4].copy_from_slice(&u32::from(count.waiters > 0).to_le_bytes());
    bytes[4..].copy_from_slice(&count.tokens.to_le_bytes());
    args.write_memory(args.integer(0).unwrap_or(0) + 4, &bytes)
}

fn init(args: &dyn Args, semaphores: &Semaphores, _: &State) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let shared = args.integer(1).unwrap_or(0) as u32;
    let tokens = args.integer(2).unwrap_or(0) as u32;
    if address == 0 || tokens > MAXIMUM {
        return Ok(INVALID);
    }
    let mut bytes = [0u8; BYTES];
    for (index, word) in [MAGIC, 0, tokens, shared].iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    if args.write_memory(address, &bytes).is_err() {
        return Ok(INVALID);
    }
    let semaphore = Semaphore {
        count: Mutex::new(Count { tokens, waiters: 0 }),
        wake: Condvar::new(),
    };
    let mut semaphores = semaphores.lock().map_err(|_| poisoned())?;
    semaphores.insert(address, Arc::new(semaphore));
    Ok(0)
}

fn wait(args: &dyn Args, semaphores: &Semaphores, sync: &State) -> Result<u64, RegistryError> {
    let Some(semaphore) = find(args, semaphores)? else {
        return Ok(INVALID);
    };
    let mut count = semaphore.lock()?;
    if count.tokens == 0 {
        count.waiters += 1;
        mirror(args, &count)?;
        while count.tokens == 0 {
            count = step(sync, &semaphore.wake, count, None, "sem_wait")?.0;
        }
        count.waiters -= 1;
    }
    count.tokens -= 1;
    mirror(args, &count)?;
    Ok(0)
}

fn post(args: &dyn Args, semaphores: &Semaphores, _: &State) -> Result<u64, RegistryError> {
    let Some(semaphore) = find(args, semaphores)? else {
        return Ok(INVALID);
    };
    let mut count = semaphore.lock()?;
    if count.tokens == MAXIMUM {
        return Ok(OVERFLOW);
    }
    count.tokens += 1;
    mirror(args, &count)?;
    semaphore.wake.notify_one();
    Ok(0)
}

fn destroy(args: &dyn Args, semaphores: &Semaphores, _: &State) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let mut semaphores = semaphores.lock().map_err(|_| poisoned())?;
    if semaphores.remove(&address).is_none() {
        return Ok(INVALID);
    }
    args.write_memory(address, &[0; BYTES])?;
    Ok(0)
}
