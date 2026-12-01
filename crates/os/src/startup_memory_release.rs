//! `sceKernelReleaseDirectMemory(start, length)` and its checked form: the physical range goes
//! back to the free pool, and every part of a direct mapping that showed it is unmapped. A
//! length of zero does nothing; both answer 0.
//! reference-matched: shadPS4Plus `kernel/memory.cpp:80-97` (both entry points, the zero
//! length), `core/memory.cpp:227-277` (`MemoryManager::Free`: direct mappings over the range are
//! unmapped, then the range is carved free whatever allocations it crosses).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::startup_memory::DirectMemory;
use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";

pub(crate) fn register(
    registry: &mut Registry,
    memory: &DirectMemory,
) -> Result<(), RegistryError> {
    let names = [
        ("MBuItvba6z8", "sceKernelReleaseDirectMemory"),
        ("hwVSPCmp5tM", "sceKernelCheckedReleaseDirectMemory"),
    ];
    for (nid, name) in names {
        let memory = memory.clone();
        registry.register_with_arity(
            LIBKERNEL,
            nid,
            name,
            2,
            Arc::new(move |args| release(&memory, name, args)),
        )?;
    }
    Ok(())
}

fn release(
    memory: &DirectMemory,
    name: &'static str,
    args: &dyn Args,
) -> Result<Value, RegistryError> {
    let start = args.integer(0).unwrap_or(0);
    let length = args.integer(1).unwrap_or(0);
    if length == 0 {
        return Ok(Value::Integer(0));
    }
    let end = start.saturating_add(length);
    let poisoned = || RegistryError::new(name, "state", "lock poisoned");
    let mut mappings = memory.mappings.lock().map_err(|_| poisoned())?;
    let mut kept = BTreeMap::new();
    for (&address, &(size, physical)) in mappings.iter() {
        let from = start.max(physical);
        let to = end.min(physical.saturating_add(size));
        if from >= to {
            kept.insert(address, (size, physical));
            continue;
        }
        let gone = address + (from - physical);
        args.unmap_memory(gone, to - from)?;
        if from > physical {
            kept.insert(address, (from - physical, physical));
        }
        if to < physical + size {
            kept.insert(gone + (to - from), (physical + size - to, to));
        }
    }
    *mappings = kept;
    drop(mappings);
    let mut allocations = memory.allocations.lock().map_err(|_| poisoned())?;
    *allocations = carve(&allocations, start, end);
    Ok(Value::Integer(0))
}

/// The allocations with `[start, end)` cut out of each one it crosses.
fn carve(
    allocations: &BTreeMap<u64, (u64, u32)>,
    start: u64,
    end: u64,
) -> BTreeMap<u64, (u64, u32)> {
    let mut kept = BTreeMap::new();
    for (&address, &(size, kind)) in allocations {
        let finish = address.saturating_add(size);
        if finish <= start || address >= end {
            kept.insert(address, (size, kind));
            continue;
        }
        if address < start {
            kept.insert(address, (start - address, kind));
        }
        if finish > end {
            kept.insert(end, (finish - end, kind));
        }
    }
    kept
}
