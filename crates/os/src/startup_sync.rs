use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::startup_attributes::{Attributes, read_pointer};
use crate::{Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let attributes = Attributes::default();
    attributes.register(registry)?;
    let mutexes = Arc::new(Mutex::new(BTreeMap::<u64, Box<[u32; 2]>>::new()));
    register_mutex_init(registry, attributes, mutexes.clone())?;
    register_mutex_lock(registry, mutexes.clone())?;
    register_mutex_unlock(registry, mutexes)?;
    register_cond_init(registry)
}

fn register_mutex_init(
    registry: &mut Registry,
    attributes: Attributes,
    mutexes: Arc<Mutex<BTreeMap<u64, Box<[u32; 2]>>>>,
) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "cmo1RIYva9o",
        "scePthreadMutexInit",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            let attribute = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let Some(kind) = attributes.kind(args, attribute)? else {
                return Ok(Value::Integer(INVALID));
            };
            let mut object = Box::new([kind, 0]);
            let address = object.as_mut_ptr() as u64;
            args.write_memory(output, &address.to_le_bytes())?;
            mutexes
                .lock()
                .map_err(|_| RegistryError::new("scePthreadMutexInit", "state", "lock poisoned"))?
                .insert(address, object);
            Ok(Value::Integer(0))
        }),
    )
}

fn register_mutex_lock(
    registry: &mut Registry,
    mutexes: Arc<Mutex<BTreeMap<u64, Box<[u32; 2]>>>>,
) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "9UK1vLZQft4",
        "scePthreadMutexLock",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            if pointer == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = mutexes
                .lock()
                .map_err(|_| RegistryError::new("scePthreadMutexLock", "state", "lock poisoned"))?;
            let Some(object) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            if object[1] == 0 {
                object[1] = 1;
                return Ok(Value::Integer(0));
            }
            if object[0] == 2 {
                object[1] = object[1].saturating_add(1);
                return Ok(Value::Integer(0));
            }
            Ok(Value::Integer(0x8002_0023))
        }),
    )
}

fn register_mutex_unlock(
    registry: &mut Registry,
    mutexes: Arc<Mutex<BTreeMap<u64, Box<[u32; 2]>>>>,
) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "tn3VlD0hG60",
        "scePthreadMutexUnlock",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            if pointer == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = mutexes.lock().map_err(|_| {
                RegistryError::new("scePthreadMutexUnlock", "state", "lock poisoned")
            })?;
            let Some(object) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            if object[1] == 0 {
                return Ok(Value::Integer(0x8002_0001));
            }
            object[1] -= 1;
            Ok(Value::Integer(0))
        }),
    )
}

fn register_cond_init(registry: &mut Registry) -> Result<(), RegistryError> {
    let conditions = Arc::new(Mutex::new(BTreeMap::<u64, Box<u64>>::new()));
    registry.register(
        LIBKERNEL,
        "2Tb92quprl0",
        "scePthreadCondInit",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let mut object = Box::new(0);
            let address = (&mut *object as *mut u64) as u64;
            args.write_memory(output, &address.to_le_bytes())?;
            conditions
                .lock()
                .map_err(|_| RegistryError::new("scePthreadCondInit", "state", "lock poisoned"))?
                .insert(address, object);
            Ok(Value::Integer(0))
        }),
    )
}
