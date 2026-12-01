//! `sceKernelMunmap(address, length)`: the range, widened to whole 16 KiB pages, leaves the
//! guest's mapped memory, and the flexible budget it held is free again. PS4 libc returns the
//! top of its heap this way. A length of zero is EINVAL. Only flexible mappings are tracked
//! here, so a range that is not wholly flexible memory fails by name instead of being unmapped
//! without its owner (direct or `mmap` memory) knowing.
//! reference-matched: shadPS4Plus `kernel/memory.cpp:714-721` (the zero length),
//! `core/memory.cpp:664-674` (the address aligned down, the length up) and `:676-754` (a
//! flexible area gives its bytes back to the flexible budget).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::startup_flexible::Mappings;
use crate::{Args, Registry, RegistryError, Value};

const NID: &str = "cQke9UuBQOk";
const NAME: &str = "sceKernelMunmap";
const INVALID: u64 = 0x8002_0016;
const PAGE: u64 = 0x4000;

pub(crate) fn register(registry: &mut Registry, flexible: Mappings) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libkernel",
        NID,
        NAME,
        2,
        Arc::new(move |args| unmap(&flexible, args)),
    )
}

fn unmap(flexible: &Mappings, args: &dyn Args) -> Result<Value, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let length = args.integer(1).unwrap_or(0);
    if length == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let start = address & !(PAGE - 1);
    let overflow = || RegistryError::new(NAME, "range", "address overflow");
    let end = length
        .checked_next_multiple_of(PAGE)
        .and_then(|size| start.checked_add(size))
        .ok_or_else(overflow)?;
    let mut ranges = flexible
        .lock()
        .map_err(|_| RegistryError::new(NAME, "state", "lock poisoned"))?;
    let Some(kept) = without(&ranges, start, end) else {
        return Err(RegistryError::new(
            "Unimplemented",
            format!("libkernel:{NID}:{NAME}"),
            format!("{start:#x}..{end:#x} is not wholly flexible memory"),
        ));
    };
    args.unmap_memory(start, end - start)?;
    *ranges = kept;
    Ok(Value::Integer(0))
}

/// The mappings with `[start, end)` cut out, or `None` when part of that range is in none.
fn without(ranges: &BTreeMap<u64, u64>, start: u64, end: u64) -> Option<BTreeMap<u64, u64>> {
    let mut kept = BTreeMap::new();
    let mut covered = start;
    for (&address, &size) in ranges {
        let finish = address.saturating_add(size);
        if finish <= start || address >= end {
            kept.insert(address, size);
            continue;
        }
        if address > covered {
            return None;
        }
        covered = covered.max(finish);
        if address < start {
            kept.insert(address, start - address);
        }
        if finish > end {
            kept.insert(end, finish - end);
        }
    }
    (covered >= end).then_some(kept)
}
