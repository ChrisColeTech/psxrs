//! Thread-specific data: `scePthreadKeyCreate`, `...KeyDelete`, `...Setspecific`,
//! `...Getspecific` and their POSIX names (libkernel and libScePosix). 256 keys; a key carries a
//! sequence number bumped at each creation, so a value set under a deleted key reads back null
//! from the key's next life. Values are per guest thread. A key's destructor is recorded with the
//! key and handed to the backend's runner as the thread finishes
//! (`startup_thread_specific_finish.rs`).
//! reference-matched: shadPS4Plus `kernel/threads/pthread_spec.cpp:11-14,16-41,96-134,155-162`
//! (256 keys, EAGAIN when full, EINVAL for an unallocated or out-of-range key, the seqno check,
//! getspecific null for any invalid key; `ORBIS()` = `0x80020000 | errno` for the sce names).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::startup_sync::current_thread;
use crate::{Args, Registry, RegistryError, Value};

pub(crate) const KEYS: usize = 256;
const SCE_ERROR: u64 = 0x8002_0000;
const AGAIN: u64 = 35;
const INVALID: u64 = 22;

#[derive(Default)]
pub(crate) struct Table {
    /// Per key: allocated, sequence number, destructor.
    pub keys: Vec<(bool, u64, u64)>,
    /// Per (thread, key): value and the key's sequence number when set.
    pub values: BTreeMap<(u64, usize), (u64, u64)>,
    /// Per finishing thread: the destructor pass it is in and the next key to look at.
    pub finishing: BTreeMap<u64, (u32, usize)>,
}

#[derive(Clone)]
pub(crate) struct Keys(Arc<Mutex<Table>>);

impl Keys {
    pub(crate) fn lock(&self) -> Result<std::sync::MutexGuard<'_, Table>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new("pthread keys", "state", "lock poisoned"))
    }
}

type Operation = fn(&dyn Args, &Keys) -> Result<Result<u64, u64>, RegistryError>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let keys = Keys(Arc::new(Mutex::new(Table {
        keys: vec![(false, 0, 0); KEYS],
        ..Table::default()
    })));
    crate::startup_thread_specific_finish::register(registry, &keys)?;
    let operations: [(&str, &str, &str, &str, Operation); 4] = [
        (
            "geDaqgH9lTg",
            "scePthreadKeyCreate",
            "mqULNdimTn0",
            "pthread_key_create",
            create,
        ),
        (
            "PrdHuuDekhY",
            "scePthreadKeyDelete",
            "6BpEZuDT7YI",
            "pthread_key_delete",
            delete,
        ),
        (
            "+BzXYkqYeLE",
            "scePthreadSetspecific",
            "WrOLvHU0yQM",
            "pthread_setspecific",
            set,
        ),
        (
            "eoht7mQOCmo",
            "scePthreadGetspecific",
            "0-KXaS70xy4",
            "pthread_getspecific",
            get,
        ),
    ];
    for (sce_nid, sce_name, posix_nid, posix_name, operation) in operations {
        let state = keys.clone();
        registry.register(
            "libkernel",
            sce_nid,
            sce_name,
            Arc::new(move |args| {
                Ok(Value::Integer(match operation(args, &state)? {
                    Ok(value) => value,
                    Err(errno) => SCE_ERROR | errno,
                }))
            }),
        )?;
        for library in ["libkernel", "libScePosix"] {
            let state = keys.clone();
            registry.register(
                library,
                posix_nid,
                posix_name,
                Arc::new(move |args| {
                    Ok(Value::Integer(match operation(args, &state)? {
                        Ok(value) => value,
                        Err(errno) => errno,
                    }))
                }),
            )?;
        }
    }
    Ok(())
}

fn create(args: &dyn Args, keys: &Keys) -> Result<Result<u64, u64>, RegistryError> {
    let output = args.integer(0).unwrap_or(0);
    if output == 0 {
        return Ok(Err(INVALID));
    }
    let mut table = keys.lock()?;
    let Some(index) = table.keys.iter().position(|key| !key.0) else {
        return Ok(Err(AGAIN));
    };
    args.write_memory(output, &(index as u32).to_le_bytes())?;
    let key = &mut table.keys[index];
    *key = (true, key.1 + 1, args.integer(1).unwrap_or(0));
    Ok(Ok(0))
}

fn delete(args: &dyn Args, keys: &Keys) -> Result<Result<u64, u64>, RegistryError> {
    let index = args.integer(0).unwrap_or(u64::MAX) as u32 as usize;
    let mut table = keys.lock()?;
    match table.keys.get_mut(index) {
        Some(key) if key.0 => {
            key.0 = false;
            Ok(Ok(0))
        }
        _ => Ok(Err(INVALID)),
    }
}

fn set(args: &dyn Args, keys: &Keys) -> Result<Result<u64, u64>, RegistryError> {
    let index = args.integer(0).unwrap_or(u64::MAX) as u32 as usize;
    let value = args.integer(1).unwrap_or(0);
    let thread = current_thread(args)?;
    let mut table = keys.lock()?;
    let Some(&(true, sequence, _)) = table.keys.get(index) else {
        return Ok(Err(INVALID));
    };
    table.values.insert((thread, index), (value, sequence));
    Ok(Ok(0))
}

fn get(args: &dyn Args, keys: &Keys) -> Result<Result<u64, u64>, RegistryError> {
    let index = args.integer(0).unwrap_or(u64::MAX) as u32 as usize;
    let thread = current_thread(args)?;
    let table = keys.lock()?;
    let value = match (table.keys.get(index), table.values.get(&(thread, index))) {
        (Some(&(true, sequence, _)), Some(&(value, set_under))) if set_under == sequence => value,
        _ => 0,
    };
    Ok(Ok(value))
}
