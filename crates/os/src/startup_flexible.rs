//! Flexible memory: `sceKernelMapNamedFlexibleMemory` / `sceKernelMapFlexibleMemory` map anonymous
//! read/write memory through the backend (the hint read from and the address written to
//! `*addr_in_out`), within the process's flexible budget, and `sceKernelAvailableFlexibleMemorySize`
//! reports what is left. PS4 libc grows its heap this way. The budget is the process's flexible
//! size less the 64 MiB the system keeps. reference-matched: shadPS4Plus
//! `src/core/libraries/kernel/memory.cpp:260-291` (length, name and flags), `memory.h:15` (the
//! reserved base), `src/core/memory.cpp:52,357-364,475` (budget, EINVAL when exceeded, usage).

mod memory_type;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

/// The flexible mappings: guest address to length. Their sum is the budget spent.
pub(crate) type Mappings = Arc<Mutex<BTreeMap<u64, u64>>>;

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const NAME_TOO_LONG: u64 = 0x8002_003f;
const PAGE: u64 = 0x4000;
const RESERVED: u64 = 64 << 20;
const NAME_LENGTH: usize = 32;

/// Registers the flexible-memory calls over a process whose flexible size is `flexible_size`.
pub fn register_flexible_memory(
    registry: &mut Registry,
    flexible_size: u64,
) -> Result<(), RegistryError> {
    let budget = flexible_size.saturating_sub(RESERVED);
    let usage: Mappings = Arc::new(Mutex::new(BTreeMap::new()));
    crate::startup_munmap::register(registry, Arc::clone(&usage))?;
    memory_type::register(registry, Arc::clone(&usage))?;
    for (nid, name, named) in [
        ("mL8NDH86iQI", "sceKernelMapNamedFlexibleMemory", true),
        ("IWIBBdTHit4", "sceKernelMapFlexibleMemory", false),
    ] {
        let usage = Arc::clone(&usage);
        registry.register(
            LIBKERNEL,
            nid,
            name,
            Arc::new(move |args| map(args, &usage, budget, named, name)),
        )?;
    }
    registry.register(
        LIBKERNEL,
        "aNz11fnnzi4",
        "sceKernelAvailableFlexibleMemorySize",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let mapped = usage.lock().map_err(|_| {
                RegistryError::new("sceKernelAvailableFlexibleMemorySize", "state", "poisoned")
            })?;
            let used: u64 = mapped.values().sum();
            args.write_memory(output, &budget.saturating_sub(used).to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}

fn map(
    args: &dyn Args,
    usage: &Mutex<BTreeMap<u64, u64>>,
    budget: u64,
    named: bool,
    name: &'static str,
) -> Result<Value, RegistryError> {
    let output = args.integer(0).unwrap_or(0);
    let length = args.integer(1).unwrap_or(0);
    let protection = args.integer(2).unwrap_or(0) as u32;
    let flags = args.integer(3).unwrap_or(0);
    if length == 0 || !length.is_multiple_of(PAGE) {
        return Ok(Value::Integer(INVALID));
    }
    if named {
        let label = args.integer(4).unwrap_or(0);
        if label == 0 {
            return Ok(Value::Integer(FAULT));
        }
        let mut bytes = [0u8; NAME_LENGTH];
        args.read_memory(label, &mut bytes)?;
        if !bytes.contains(&0) {
            return Ok(Value::Integer(NAME_TOO_LONG));
        }
    }
    if output == 0 {
        return Ok(Value::Integer(FAULT));
    }
    let mut ranges = usage
        .lock()
        .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))?;
    let used: u64 = ranges.values().sum();
    if used.saturating_add(length) > budget {
        return Ok(Value::Integer(INVALID));
    }
    let mut hint = [0u8; 8];
    args.read_memory(output, &mut hint)?;
    let mapped = args.map_memory(
        u64::from_le_bytes(hint),
        length,
        protection,
        flags,
        u64::MAX,
        PAGE,
    )?;
    args.write_memory(output, &mapped.to_le_bytes())?;
    ranges.insert(mapped, length);
    Ok(Value::Integer(0))
}
