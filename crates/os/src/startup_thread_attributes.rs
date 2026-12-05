use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::startup_attributes::read_pointer;
use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ThreadAttribute {
    pub detached: bool,
    pub inherit_scheduler: bool,
    pub stack_size: u64,
    pub priority: i32,
    /// CPU mask; all ones while none was set (shadPS4Plus `threads/pthread_attr.cpp:232-246`,
    /// PS4Recomp `kernel/threading/ps4_pthread_attr.c:42-50`).
    pub affinity: u64,
    /// 1 FIFO (the default), 2 other, 3 round-robin (shadPS4Plus `pthread_attr.cpp:20-27`).
    pub policy: u32,
    /// The guard area below the stack a title asks for (`scePthreadAttrSetguardsize`); host
    /// threads keep the host's own guard page. 0 by default (shadPS4Plus `pthread_attr.cpp:34`).
    pub guard_size: u64,
}

impl ThreadAttribute {
    /// `scePthreadAttrInit`'s values, also a thread's attributes when created without any.
    pub(crate) const DEFAULT: Self = Self {
        detached: false,
        inherit_scheduler: true,
        stack_size: 1 << 20,
        priority: 700,
        affinity: u64::MAX,
        policy: 1,
        guard_size: 0,
    };
}

#[derive(Clone)]
pub(crate) struct ThreadAttributes(Arc<Mutex<BTreeMap<u64, Box<ThreadAttribute>>>>);

impl ThreadAttributes {
    pub(crate) fn get(&self, address: u64) -> Result<Option<ThreadAttribute>, RegistryError> {
        self.update(address, |value| *value)
    }

    /// Applies `change` to an existing attribute object; None if the handle names none.
    pub(crate) fn update<T>(
        &self,
        address: u64,
        change: impl FnOnce(&mut ThreadAttribute) -> T,
    ) -> Result<Option<T>, RegistryError> {
        let mut attributes = self
            .0
            .lock()
            .map_err(|_| RegistryError::new("pthread attributes", "state", "lock poisoned"))?;
        Ok(attributes
            .get_mut(&address)
            .map(|attribute| change(attribute)))
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<ThreadAttributes, RegistryError> {
    let attributes = Arc::new(Mutex::new(BTreeMap::<u64, Box<ThreadAttribute>>::new()));
    let init = Arc::clone(&attributes);
    let destroy = Arc::clone(&attributes);
    let inherit = Arc::clone(&attributes);
    let schedule = Arc::clone(&attributes);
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
            let mut object = Box::new(ThreadAttribute::DEFAULT);
            let address = (&mut *object) as *mut ThreadAttribute as u64;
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
            attribute.detached = value != 0;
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
            if pointer == 0 || !matches!(value, 0 | 4) {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = inherit.lock().map_err(|_| {
                RegistryError::new("scePthreadAttrSetinheritsched", "state", "lock poisoned")
            })?;
            let Some(attribute) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            attribute.inherit_scheduler = value == 4;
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
            if !(256..=767).contains(&priority) {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = schedule.lock().map_err(|_| {
                RegistryError::new("scePthreadAttrSetschedparam", "state", "lock poisoned")
            })?;
            let Some(attribute) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            attribute.priority = priority;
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
            if pointer == 0 || size < 0x4000 {
                return Ok(Value::Integer(INVALID));
            }
            let address = read_pointer(args, pointer)?;
            let mut objects = stack.lock().map_err(|_| {
                RegistryError::new("scePthreadAttrSetstacksize", "state", "lock poisoned")
            })?;
            let Some(attribute) = objects.get_mut(&address) else {
                return Ok(Value::Integer(INVALID));
            };
            attribute.stack_size = size;
            Ok(Value::Integer(0))
        }),
    )?;
    Ok(ThreadAttributes(attributes))
}
