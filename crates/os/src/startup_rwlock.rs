use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex};

use crate::startup_attributes::read_pointer;
use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const BUSY: u64 = 0x8002_0010;

#[derive(Default)]
struct RwLock {
    readers: u32,
    writer: bool,
}

#[derive(Default)]
struct LockState {
    objects: Mutex<BTreeMap<u64, Box<RwLock>>>,
    wake: Condvar,
}

type Locks = Arc<LockState>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let locks: Locks = Arc::default();
    register_init(registry, Arc::clone(&locks))?;
    register_lock(
        registry,
        "Ox9i0c7L5w0",
        "scePthreadRwlockRdlock",
        Arc::clone(&locks),
        false,
        false,
    )?;
    register_lock(
        registry,
        "mqdNorrB+gI",
        "scePthreadRwlockWrlock",
        Arc::clone(&locks),
        true,
        false,
    )?;
    register_lock(
        registry,
        "XD3mDeybCnk",
        "scePthreadRwlockTryrdlock",
        Arc::clone(&locks),
        false,
        true,
    )?;
    register_lock(
        registry,
        "bIHoZCTomsI",
        "scePthreadRwlockTrywrlock",
        Arc::clone(&locks),
        true,
        true,
    )?;
    register_unlock(registry, Arc::clone(&locks))?;
    register_destroy(registry, locks)
}

fn register_init(registry: &mut Registry, locks: Locks) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "6ULAa0fq4jA",
        "scePthreadRwlockInit",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let mut object = Box::<RwLock>::default();
            let address = (&mut *object as *mut RwLock) as u64;
            args.write_memory(output, &address.to_le_bytes())?;
            state(&locks, "scePthreadRwlockInit")?.insert(address, object);
            Ok(Value::Integer(0))
        }),
    )
}

fn register_lock(
    registry: &mut Registry,
    nid: &str,
    name: &'static str,
    locks: Locks,
    write: bool,
    try_only: bool,
) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        nid,
        name,
        Arc::new(move |args| {
            let address = read_pointer(args, args.integer(0).unwrap_or(0))?;
            let mut objects = state(&locks, name)?;
            loop {
                let Some(lock) = objects.get_mut(&address) else {
                    return Ok(Value::Integer(INVALID));
                };
                if !lock.writer && (!write || lock.readers == 0) {
                    if write {
                        lock.writer = true;
                    } else {
                        lock.readers += 1;
                    }
                    return Ok(Value::Integer(0));
                }
                if try_only {
                    return Ok(Value::Integer(BUSY));
                }
                objects = locks
                    .wake
                    .wait(objects)
                    .map_err(|_| RegistryError::new(name, "state", "wait lock poisoned"))?;
            }
        }),
    )
}

fn register_unlock(registry: &mut Registry, locks: Locks) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "+L98PIbGttk",
        "scePthreadRwlockUnlock",
        Arc::new(move |args| {
            let address = read_pointer(args, args.integer(0).unwrap_or(0))?;
            let mut objects = state(&locks, "scePthreadRwlockUnlock")?;
            let Some(lock) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            if lock.writer {
                lock.writer = false;
            } else if lock.readers != 0 {
                lock.readers -= 1;
            } else {
                return Ok(Value::Integer(INVALID));
            }
            drop(objects);
            locks.wake.notify_all();
            Ok(Value::Integer(0))
        }),
    )
}

fn register_destroy(registry: &mut Registry, locks: Locks) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "BB+kb08Tl9A",
        "scePthreadRwlockDestroy",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let address = read_pointer(args, pointer)?;
            let mut objects = state(&locks, "scePthreadRwlockDestroy")?;
            if objects
                .get(&address)
                .is_some_and(|lock| lock.writer || lock.readers != 0)
            {
                return Ok(Value::Integer(BUSY));
            }
            Ok(Value::Integer(if objects.remove(&address).is_some() {
                0
            } else {
                INVALID
            }))
        }),
    )
}

fn state<'a>(
    locks: &'a Locks,
    name: &'static str,
) -> Result<std::sync::MutexGuard<'a, BTreeMap<u64, Box<RwLock>>>, RegistryError> {
    locks
        .objects
        .lock()
        .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
}
