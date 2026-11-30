use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::startup_attributes::read_pointer;
use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let attributes = Arc::new(Mutex::new(BTreeMap::<u64, Box<[u64; 6]>>::new()));
    let init = Arc::clone(&attributes);
    let destroy = Arc::clone(&attributes);
    let inherit = Arc::clone(&attributes);
    let stack = Arc::clone(&attributes);
    registry.register(
        "libkernel",
        "nsYoNRywwNg",
        "scePthreadAttrInit",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let mut object = Box::new([0, 0, 0, 0, u64::MAX, 0]);
            let address = object.as_mut_ptr() as u64;
            args.write_memory(output, &address.to_le_bytes())?;
            init.lock()
                .map_err(|_| RegistryError::new("scePthreadAttrInit", "state", "lock poisoned"))?
                .insert(address, object);
            Ok(Value::Integer(0))
        }),
    )?;
    let detach = Arc::clone(&attributes);
    registry.register(
        "libkernel",
        "-Wreprtu0Qs",
        "scePthreadAttrSetdetachstate",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let value = args.integer(1).unwrap_or(u64::MAX);
            if pointer == 0 || value > 1 {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = detach.lock().map_err(|_| {
                RegistryError::new("scePthreadAttrSetdetachstate", "state", "lock poisoned")
            })?;
            let Some(attribute) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            attribute[0] = value;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libkernel",
        "62KCwEMmzcM",
        "scePthreadAttrDestroy",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            if pointer == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let removed = destroy
                .lock()
                .map_err(|_| RegistryError::new("scePthreadAttrDestroy", "state", "lock poisoned"))?
                .remove(&address)
                .is_some();
            if !removed {
                return Ok(Value::Integer(INVALID));
            }
            args.write_memory(pointer, &0u64.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libkernel",
        "eXbUSpEaTsA",
        "scePthreadAttrSetinheritsched",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let value = args.integer(1).unwrap_or(u64::MAX);
            if pointer == 0 || value > 1 {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = inherit.lock().map_err(|_| {
                RegistryError::new("scePthreadAttrSetinheritsched", "state", "lock poisoned")
            })?;
            let Some(attribute) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            attribute[1] = value;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libkernel",
        "DzES9hQF4f4",
        "scePthreadAttrSetschedparam",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let parameter = args.integer(1).unwrap_or(0);
            if pointer == 0 || parameter == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let mut bytes = [0; 4];
            args.read_memory(parameter, &mut bytes)?;
            let priority = i32::from_le_bytes(bytes);
            if !(0..=767).contains(&priority) {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = attributes.lock().map_err(|_| {
                RegistryError::new("scePthreadAttrSetschedparam", "state", "lock poisoned")
            })?;
            let Some(attribute) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            attribute[3] = priority as u64;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libkernel",
        "UTXzJbWhhTE",
        "scePthreadAttrSetstacksize",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let size = args.integer(1).unwrap_or(0);
            if pointer == 0 || size < 0x4000 || size & 0x3fff != 0 {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = stack.lock().map_err(|_| {
                RegistryError::new("scePthreadAttrSetstacksize", "state", "lock poisoned")
            })?;
            let Some(attribute) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            attribute[2] = size;
            Ok(Value::Integer(0))
        }),
    )
}
