mod lock;
mod protect;
mod prt;
mod query;
mod reserve;
mod virtual_query;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const ERROR_INVALID_ARGUMENT: u64 = 0x8002_0016;
const ERROR_TRY_AGAIN: u64 = 0x8002_0023;
const ERROR_BAD_ADDRESS: u64 = 0x8002_000e;
/// The direct-memory page: lengths and alignments are multiples of it; alignment 0 means it.
const DIRECT_PAGE: u64 = 0x4000;
/// The largest memory type `sceKernelAllocateDirectMemory` accepts (shadPS4 `memory.cpp:40`),
/// unless `DirectMemory::any_type` is set.
const MAX_MEMORY_TYPE: u32 = 10;

/// The physical allocations (start to size and type) and the direct mappings that show them
/// (guest address to size and physical start).
#[derive(Clone)]
pub(crate) struct DirectMemory {
    size: u64,
    /// An allocation may have any memory type (`KernelServices::accept_any_direct_memory_type`).
    pub(crate) any_type: Arc<AtomicBool>,
    pub(crate) allocations: Arc<Mutex<BTreeMap<u64, (u64, u32)>>>,
    pub(crate) mappings: Arc<Mutex<BTreeMap<u64, (u64, u64)>>>,
}

pub(crate) fn register(registry: &mut Registry, size: u64) -> Result<DirectMemory, RegistryError> {
    let memory = DirectMemory {
        size,
        any_type: Arc::default(),
        allocations: Arc::new(Mutex::new(BTreeMap::new())),
        mappings: Arc::new(Mutex::new(BTreeMap::new())),
    };
    crate::startup_memory_release::register(registry, &memory)?;
    protect::register(registry)?;
    reserve::register(registry)?;
    lock::register(registry)?;
    prt::register(registry)?;
    query::register(registry, memory.clone())?;
    virtual_query::register(registry, memory.clone())?;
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
        Arc::new(move |args| allocate(&allocate_memory, args)),
    )?;
    registry.register_with_arity(
        LIBKERNEL,
        "WFcfL2lzido",
        "sceKernelQueryMemoryProtection",
        4,
        Arc::new(query_protection),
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
            let mut mappings = map_memory.mappings.lock().map_err(|_| {
                RegistryError::new("sceKernelMapDirectMemory", "state", "lock poisoned")
            })?;
            mappings.insert(address, (length, physical));
            Ok(Value::Integer(0))
        }),
    )?;
    Ok(memory)
}

/// `sceKernelAllocateDirectMemory(start, end, length, alignment, type, *out)`: arguments are
/// checked in shadPS4's order (negative bounds, a length or a non-zero alignment that is not a
/// 16 KiB multiple, a type above 10, a null output: EINVAL); alignment 0 is 16 KiB; the search
/// end is clamped to the direct-memory size; a range too small or with no free fit is EAGAIN.
fn allocate(memory: &DirectMemory, args: &dyn crate::Args) -> Result<Value, RegistryError> {
    let start = args.integer(0).unwrap_or(0);
    let end = args.integer(1).unwrap_or(0);
    let length = args.integer(2).unwrap_or(0);
    let alignment = args.integer(3).unwrap_or(0);
    let memory_type = args.integer(4).unwrap_or(0) as u32;
    let output = args.integer(5).unwrap_or(0);
    if (start as i64) < 0
        || (end as i64) < 0
        || length == 0
        || !length.is_multiple_of(DIRECT_PAGE)
        || !alignment.is_multiple_of(DIRECT_PAGE)
        || (memory_type > MAX_MEMORY_TYPE && !memory.any_type.load(Ordering::SeqCst))
        || output == 0
    {
        return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
    }
    let alignment = alignment.max(DIRECT_PAGE);
    let end = end.min(memory.size);
    if end <= start || end - start < length {
        return Ok(Value::Integer(ERROR_TRY_AGAIN));
    }
    let mut allocations = memory.allocations.lock().map_err(|_| {
        RegistryError::new("sceKernelAllocateDirectMemory", "state", "lock poisoned")
    })?;
    let mut candidate = align(start, alignment);
    for (&address, &(bytes, _)) in allocations.iter() {
        let finish = address.saturating_add(bytes);
        if finish <= candidate {
            continue;
        }
        if candidate.saturating_add(length) <= address {
            break;
        }
        candidate = align(finish, alignment);
    }
    if candidate.saturating_add(length) > end {
        return Ok(Value::Integer(ERROR_TRY_AGAIN));
    }
    allocations.insert(candidate, (length, memory_type));
    args.write_memory(output, &candidate.to_le_bytes())?;
    Ok(Value::Integer(0))
}

/// `sceKernelQueryMemoryProtection(address, *start, *end, *prot)`: the recorded range that holds
/// the address and its Orbis protection. An address no range holds but that is mapped stops by
/// name (this table describes neither flexible memory, nor the image, nor stacks); an address
/// nothing maps is EACCES. reference-matched: shadPS4 `kernel/memory.cpp:424-427` (the query) and
/// `ToOrbisError` (EACCES for an unmapped address); the export `WFcfL2lzido`.
fn query_protection(args: &dyn Args) -> Result<Value, RegistryError> {
    const ERROR_ACCESS: u64 = 0x8002_000d;
    let address = args.integer(0).unwrap_or(0);
    if let Some((start, end, protection)) = args.memory_region(address)? {
        args.write_memory(args.integer(1).unwrap_or(0), &start.to_le_bytes())?;
        args.write_memory(args.integer(2).unwrap_or(0), &end.to_le_bytes())?;
        args.write_memory(args.integer(3).unwrap_or(0), &protection.to_le_bytes())?;
        return Ok(Value::Integer(0));
    }
    // fallthrough: an address no recorded range holds.
    if args.memory_protection(address)?.is_some() || args.is_mapped(address, 1)? {
        let detail = format!("{address:#x} is mapped but is not a range this table describes");
        return Err(RegistryError::new(
            "Unimplemented",
            "sceKernelQueryMemoryProtection",
            detail,
        ));
    }
    Ok(Value::Integer(ERROR_ACCESS))
}

/// Rounds up by remainder, so any multiple of 16 KiB is a valid alignment (shadPS4's
/// `Common::AlignUp`). Callers pass values below the direct-memory size.
fn align(value: u64, alignment: u64) -> u64 {
    match value % alignment {
        0 => value,
        rest => value.saturating_add(alignment - rest),
    }
}
