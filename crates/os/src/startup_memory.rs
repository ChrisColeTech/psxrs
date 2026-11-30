use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const ERROR_INVALID_ARGUMENT: u64 = 0x8002_0016;
const ERROR_NO_MEMORY: u64 = 0x8002_000c;
const ERROR_BAD_ADDRESS: u64 = 0x8002_000e;

#[derive(Clone)]
struct DirectMemory {
    size: u64,
    allocations: Arc<Mutex<BTreeMap<u64, (u64, u32)>>>,
}

pub(crate) fn register(registry: &mut Registry, size: u64) -> Result<(), RegistryError> {
    let memory = DirectMemory {
        size,
        allocations: Arc::new(Mutex::new(BTreeMap::new())),
    };
    let allocate_memory = memory.clone();
    let map_memory = memory.clone();
    registry.register(
        LIBKERNEL,
        "pO96TwzOm5E",
        "sceKernelGetDirectMemorySize",
        Arc::new(move |_| Ok(Value::Integer(size))),
    )?;
    registry.register(
        LIBKERNEL,
        "rTXw65xmLIA",
        "sceKernelAllocateDirectMemory",
        Arc::new(move |args| {
            let start = args.integer(0).unwrap_or(0);
            let end = args.integer(1).unwrap_or(0);
            let length = args.integer(2).unwrap_or(0);
            let alignment = args.integer(3).unwrap_or(0);
            let memory_type = args.integer(4).unwrap_or(0) as u32;
            let output = args.integer(5).unwrap_or(0);
            if output == 0
                || length == 0
                || alignment < 0x4000
                || !alignment.is_power_of_two()
                || start >= end
                || end > allocate_memory.size
            {
                return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
            }
            let mut allocations = allocate_memory.allocations.lock().map_err(|_| {
                RegistryError::new("sceKernelAllocateDirectMemory", "state", "lock poisoned")
            })?;
            let mut candidate = align(start, alignment).ok_or_else(|| {
                RegistryError::new("sceKernelAllocateDirectMemory", "alignment", "overflow")
            })?;
            for (&address, &(bytes, _)) in allocations.range(start..end) {
                if candidate
                    .checked_add(length)
                    .is_some_and(|last| last <= address)
                {
                    break;
                }
                candidate = align(address.saturating_add(bytes), alignment).ok_or_else(|| {
                    RegistryError::new("sceKernelAllocateDirectMemory", "range", "overflow")
                })?;
            }
            if candidate.checked_add(length).is_none_or(|last| last > end) {
                return Ok(Value::Integer(ERROR_NO_MEMORY));
            }
            allocations.insert(candidate, (length, memory_type));
            args.write_memory(output, &candidate.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        LIBKERNEL,
        "L-Q3LEjIbgA",
        "sceKernelMapDirectMemory",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            let length = args.integer(1).unwrap_or(0);
            let protection = args.integer(2).unwrap_or(0) as u32;
            let flags = args.integer(3).unwrap_or(0);
            let physical = args.integer(4).unwrap_or(u64::MAX);
            let alignment = args.integer(5).unwrap_or(0).max(0x4000);
            if output == 0 {
                return Ok(Value::Integer(ERROR_BAD_ADDRESS));
            }
            let allocations = map_memory.allocations.lock().map_err(|_| {
                RegistryError::new("sceKernelMapDirectMemory", "state", "lock poisoned")
            })?;
            let allocated = allocations.iter().any(|(&start, &(size, _))| {
                physical >= start
                    && physical
                        .checked_add(length)
                        .is_some_and(|end| end <= start + size)
            });
            if !allocated {
                return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
            }
            drop(allocations);
            let mut bytes = [0; 8];
            args.read_memory(output, &mut bytes)?;
            let hint = u64::from_le_bytes(bytes);
            let address = args.map_memory(hint, length, protection, flags, physical, alignment)?;
            args.write_memory(output, &address.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}

fn align(value: u64, alignment: u64) -> Option<u64> {
    value
        .checked_add(alignment - 1)
        .map(|last| last & !(alignment - 1))
}
