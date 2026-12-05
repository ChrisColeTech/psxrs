#[path = "startup_thread_sched_params.rs"]
mod sched_params;
use std::sync::Arc;

use crate::startup_attributes::read_pointer;
use crate::startup_sync::State;
use crate::startup_thread_attributes::{ThreadAttribute, ThreadAttributes};
use crate::startup_thread_records::ThreadRecords;
use crate::{GuestCall, GuestThreadContext, LIFECYCLE_STOP, Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const NAME_CAPACITY: usize = 32;

pub(crate) fn register(
    registry: &mut Registry,
    attributes: ThreadAttributes,
    sync: State,
) -> Result<crate::late_modules::CreatedThreads, RegistryError> {
    let records = ThreadRecords::default();
    crate::startup_thread_records::register(registry, attributes.clone(), records.clone())?;
    crate::startup_thread_scheduling::register(registry, &attributes, &records)?;
    sched_params::register(registry, &records)?;
    let names = crate::thread_names::register(registry, records.clone())?;
    register_create(registry, attributes, records.clone(), names)?;
    register_join(registry, records.clone())?;
    register_detach(registry)?;
    register_exit(registry, records.clone())?;
    register_once(registry, sync)?;
    Ok(records.created())
}

fn register_create(
    registry: &mut Registry,
    attributes: ThreadAttributes,
    records: ThreadRecords,
    names: crate::thread_names::ThreadNames,
) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "6UgtwV+0zb4",
        "scePthreadCreate",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            let attribute = args.integer(1).unwrap_or(0);
            let entry = args.integer(2).unwrap_or(0);
            if output == 0 || entry == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let options = read_attribute(args, attribute, &attributes)?;
            let context = GuestThreadContext {
                entry,
                argument: args.integer(3).unwrap_or(0),
                stack_size: options.stack_size,
                detached: options.detached,
                priority: options.priority,
                name: read_name(args, args.integer(4).unwrap_or(0))?,
            };
            let name = context.name.clone();
            let result = names.named(name, || args.guest_call(GuestCall::Spawn(context)))?;
            if result.thread == 0 {
                return Err(RegistryError::new(
                    "scePthreadCreate",
                    "thread",
                    "backend returned a null handle",
                ));
            }
            records.started(result.thread, options)?;
            args.write_memory(output, &result.thread.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}

fn register_join(registry: &mut Registry, records: ThreadRecords) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "onNY9Byn-W8",
        "scePthreadJoin",
        Arc::new(move |args| {
            let thread = args.integer(0).unwrap_or(0);
            if thread == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let result = args.guest_call(GuestCall::Join { thread })?;
            records.ended(thread)?;
            let output = args.integer(1).unwrap_or(0);
            if output != 0 {
                args.write_memory(output, &result.value.to_le_bytes())?;
            }
            Ok(Value::Integer(0))
        }),
    )
}

fn register_detach(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "4qGrR6eoP9Y",
        "scePthreadDetach",
        Arc::new(|args| {
            let thread = args.integer(0).unwrap_or(0);
            if thread == 0 {
                return Ok(Value::Integer(INVALID));
            }
            args.guest_call(GuestCall::Detach { thread })?;
            Ok(Value::Integer(0))
        }),
    )
}

fn register_exit(registry: &mut Registry, records: ThreadRecords) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "3kg7rT0NQIs",
        "scePthreadExit",
        Arc::new(move |args| {
            let value = args.integer(0).unwrap_or(0);
            records.ended(crate::startup_sync::current_thread(args)?)?;
            args.guest_call(GuestCall::Exit { value })?;
            Err(RegistryError::new(
                "scePthreadExit",
                "lifecycle",
                "backend returned from thread exit",
            ))
        }),
    )
}

fn register_once(registry: &mut Registry, state: State) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "14bOACANTBo",
        "scePthreadOnce",
        Arc::new(move |args| {
            let control = args.integer(0).unwrap_or(0);
            let entry = args.integer(1).unwrap_or(0);
            if control == 0 || entry == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let (lock, changed) = (&state.once, &state.once_wake);
            let mut values = lock
                .lock()
                .map_err(|_| RegistryError::new("scePthreadOnce", "state", "lock poisoned"))?;
            while values.get(&control) == Some(&2) {
                if state.stopped() {
                    return Err(RegistryError::new(
                        LIFECYCLE_STOP,
                        "scePthreadOnce",
                        "stop requested while blocked in a wait",
                    ));
                }
                values =
                    crate::startup_blocking::step(&state, changed, values, None, "scePthreadOnce")?
                        .0;
            }
            if values.get(&control) == Some(&1) {
                return Ok(Value::Integer(0));
            }
            values.insert(control, 2);
            drop(values);
            let result = args.guest_call(GuestCall::Invoke { entry, argument: 0 });
            let mut values = lock
                .lock()
                .map_err(|_| RegistryError::new("scePthreadOnce", "state", "lock poisoned"))?;
            values.insert(control, if result.is_ok() { 1 } else { 0 });
            changed.notify_all();
            result?;
            Ok(Value::Integer(0))
        }),
    )
}

fn read_attribute(
    args: &dyn crate::Args,
    pointer: u64,
    attributes: &ThreadAttributes,
) -> Result<ThreadAttribute, RegistryError> {
    if pointer == 0 {
        return Ok(ThreadAttribute::DEFAULT);
    }
    let handle = read_pointer(args, pointer)?;
    attributes
        .get(handle)?
        .ok_or_else(|| RegistryError::new("scePthreadCreate", "attribute", "invalid handle"))
}

fn read_name(args: &dyn crate::Args, address: u64) -> Result<String, RegistryError> {
    if address == 0 {
        return Ok(String::new());
    }
    let mut bytes = [0; NAME_CAPACITY];
    args.read_memory(address, &mut bytes)?;
    let end = bytes.iter().position(|byte| *byte == 0).ok_or_else(|| {
        RegistryError::new("scePthreadCreate", "name", "not terminated within 32 bytes")
    })?;
    std::str::from_utf8(&bytes[..end])
        .map(str::to_owned)
        .map_err(|error| RegistryError::new("scePthreadCreate", "name", error.to_string()))
}
