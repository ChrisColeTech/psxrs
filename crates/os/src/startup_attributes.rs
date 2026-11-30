use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;

#[derive(Clone, Default)]
pub(crate) struct Attributes(Arc<Mutex<BTreeMap<u64, Box<[u32; 3]>>>>);

impl Attributes {
    pub(crate) fn register(&self, registry: &mut Registry) -> Result<(), RegistryError> {
        self.register_init(registry)?;
        self.register_destroy(registry)?;
        self.register_settype(registry)?;
        self.register_setprotocol(registry)
    }

    pub(crate) fn kind(&self, args: &dyn Args, pointer: u64) -> Result<Option<u32>, RegistryError> {
        if pointer == 0 {
            return Ok(Some(1));
        }
        let address = read_pointer(args, pointer)?;
        let objects = self
            .0
            .lock()
            .map_err(|_| RegistryError::new("mutex attributes", "state", "lock poisoned"))?;
        Ok(objects.get(&address).map(|value| value[0]))
    }

    fn register_init(&self, registry: &mut Registry) -> Result<(), RegistryError> {
        let state = self.clone();
        registry.register(
            LIBKERNEL,
            "F8bUHwAG284",
            "scePthreadMutexattrInit",
            Arc::new(move |args| {
                let output = args.integer(0).unwrap_or(0);
                if output == 0 {
                    return Ok(Value::Integer(INVALID));
                }
                let mut object = Box::new([1, 0, 0]);
                let address = object.as_mut_ptr() as u64;
                args.write_memory(output, &address.to_le_bytes())?;
                state
                    .0
                    .lock()
                    .map_err(|_| {
                        RegistryError::new("scePthreadMutexattrInit", "state", "lock poisoned")
                    })?
                    .insert(address, object);
                Ok(Value::Integer(0))
            }),
        )
    }

    fn register_destroy(&self, registry: &mut Registry) -> Result<(), RegistryError> {
        let state = self.clone();
        registry.register(
            LIBKERNEL,
            "smWEktiyyG0",
            "scePthreadMutexattrDestroy",
            Arc::new(move |args| {
                let pointer = args.integer(0).unwrap_or(0);
                if pointer == 0 {
                    return Ok(Value::Integer(INVALID));
                }
                let address = read_pointer(args, pointer)?;
                let mut objects = state.0.lock().map_err(|_| {
                    RegistryError::new("scePthreadMutexattrDestroy", "state", "lock poisoned")
                })?;
                if objects.remove(&address).is_none() {
                    return Ok(Value::Integer(INVALID));
                }
                args.write_memory(pointer, &0u64.to_le_bytes())?;
                Ok(Value::Integer(0))
            }),
        )
    }

    fn register_settype(&self, registry: &mut Registry) -> Result<(), RegistryError> {
        let state = self.clone();
        registry.register(
            LIBKERNEL,
            "iMp8QpE+XO4",
            "scePthreadMutexattrSettype",
            Arc::new(move |args| {
                let pointer = args.integer(0).unwrap_or(0);
                let kind = args.integer(1).unwrap_or(0) as u32;
                if pointer == 0 || !(1..=4).contains(&kind) {
                    return Ok(Value::Integer(INVALID));
                }
                let address = read_pointer(args, pointer)?;
                let mut objects = state.0.lock().map_err(|_| {
                    RegistryError::new("scePthreadMutexattrSettype", "state", "lock poisoned")
                })?;
                let Some(value) = objects.get_mut(&address) else {
                    return Ok(Value::Integer(INVALID));
                };
                value[0] = kind;
                Ok(Value::Integer(0))
            }),
        )
    }

    fn register_setprotocol(&self, registry: &mut Registry) -> Result<(), RegistryError> {
        let state = self.clone();
        registry.register(
            LIBKERNEL,
            "1FGvU0i9saQ",
            "scePthreadMutexattrSetprotocol",
            Arc::new(move |args| {
                let pointer = args.integer(0).unwrap_or(0);
                let protocol = args.integer(1).unwrap_or(u64::MAX) as u32;
                if pointer == 0 || protocol > 2 {
                    return Ok(Value::Integer(INVALID));
                }
                let address = read_pointer(args, pointer)?;
                let mut objects = state.0.lock().map_err(|_| {
                    RegistryError::new("scePthreadMutexattrSetprotocol", "state", "lock poisoned")
                })?;
                let Some(value) = objects.get_mut(&address) else {
                    return Ok(Value::Integer(INVALID));
                };
                value[1] = protocol;
                Ok(Value::Integer(0))
            }),
        )
    }
}

pub(crate) fn read_pointer(args: &dyn Args, pointer: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0; 8];
    args.read_memory(pointer, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}
