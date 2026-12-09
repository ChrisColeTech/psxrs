mod lock;
mod protect;
mod prt;
mod query;
mod query_protection;
mod reserve;
mod virtual_query;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::{Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const ERROR_INVALID_ARGUMENT: u64 = 0x8002_0016;
const ERROR_TRY_AGAIN: u64 = 0x8002_0023;
const ERROR_BAD_ADDRESS: u64 = 0x8002_000e;
/// The direct-memory page: lengths and alignments are multiples of it; alignment 0 means it.
const DIRECT_PAGE: u64 = 0x4000;
/// The largest direct-memory physical address shadPS4's allocator searches (`DmemManager::
/// DMEM_MAX_ADDRESS`, `core/kernel/dmem_map.h:128`); `Allocate` clamps the search end to it.
const DMEM_MAX_ADDRESS: u64 = 0x50_0000_0000;
/// The flags `sceKernelMapDirectMemory` accepts: fixed, no-overwrite, stack, sanitizer, no
/// coalesce (`MapDirectMemoryImpl`, `kernel/memory.cpp:44-47,216-220`).
const DIRECT_MAP_FLAGS: u32 = 0x10 | 0x80 | 0x400 | 0x20_0000 | 0x40_0000;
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
    query_protection::register(registry)?;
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
            let alignment = args.integer(5).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(ERROR_BAD_ADDRESS));
            }
            // `MapDirectMemoryImpl` and `DmemManager::MapDirectMemory` (`kernel/memory.cpp:
            // 216-220`, `dmem_map.cpp:167-170`): the length is a 16 KiB multiple, the
            // alignment is 0 or a 16 KiB power of two below 2^31, the physical address is a
            // 16 KiB multiple below the allocator's 320 GiB, and only the direct-map flags.
            if length == 0
                || !length.is_multiple_of(DIRECT_PAGE)
                || !alignment.is_multiple_of(DIRECT_PAGE)
                || (alignment != 0
                    && (!alignment.is_power_of_two() || alignment.trailing_zeros() >= 31))
                || !physical.is_multiple_of(DIRECT_PAGE)
                || physical >= DMEM_MAX_ADDRESS
                || flags as u32 & !DIRECT_MAP_FLAGS != 0
            {
                return Ok(Value::Integer(ERROR_INVALID_ARGUMENT));
            }
            let alignment = alignment.max(DIRECT_PAGE);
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
/// end is clamped to the device's direct-memory size, the range that is backed (shadPS4's
/// `DmemManager::Allocate` clamps to its 320 GiB `DMEM_MAX_ADDRESS`,
/// `core/kernel/dmem_map.cpp:60-76`, but an allocation past the device's direct memory has no
/// backing); a range too small or with no free fit is EAGAIN.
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

/// Rounds up by remainder, so any multiple of 16 KiB is a valid alignment (shadPS4's
/// `Common::AlignUp`). Callers pass values below the direct-memory size.
fn align(value: u64, alignment: u64) -> u64 {
    match value % alignment {
        0 => value,
        rest => value.saturating_add(alignment - rest),
    }
}
