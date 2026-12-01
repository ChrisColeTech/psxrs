//! The named forms of the mapping calls.
//!
//! - `sceKernelMapNamedDirectMemory(*inout, length, protection, flags, physical, alignment,
//!   name)` (the name is the seventh argument, on the stack): an unreadable or null name is
//!   EFAULT and one of 32 bytes or more ENAMETOOLONG, before the mapping is looked at; then
//!   `sceKernelMapDirectMemory`. The name labels the range for debug queries, which no
//!   implemented call answers. reference-matched: rps5e `ps5hle/memory.rs:2535-2548,2748-2757`.
//! - `sceKernelMapNamedFlexibleMemoryInternal` is `sceKernelMapNamedFlexibleMemory`.
//!   reference-matched: rps5e `memory.rs:3488` (both names on one function).

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libkernel";
const MAP_DIRECT: &str = "L-Q3LEjIbgA";
const MAP_FLEXIBLE: &str = "mL8NDH86iQI";
const FAULT: u64 = 0x8002_000e;
const NAME_TOO_LONG: u64 = 0x8002_003f;
const NAME_BYTES: u64 = 32;

/// Call after the direct-memory family is registered.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    const NAME: &str = "sceKernelMapNamedDirectMemory";
    let map = registry.function(LIBRARY, MAP_DIRECT).ok_or_else(|| {
        RegistryError::new(
            NAME,
            MAP_DIRECT,
            "sceKernelMapDirectMemory is not registered",
        )
    })?;
    registry.register_with_arity(
        LIBRARY,
        "NcaWUxfMNIQ",
        NAME,
        7,
        Arc::new(
            move |args| match name_error(args, args.stack(0).unwrap_or(0)) {
                Some(code) => Ok(Value::Integer(code)),
                None => map(args),
            },
        ),
    )
}

/// The flexible form, for a run that has flexible memory.
pub(super) fn register_flexible(registry: &mut Registry) -> Result<(), RegistryError> {
    let Some(map) = registry.function(LIBRARY, MAP_FLEXIBLE) else {
        return Ok(());
    };
    let name = "sceKernelMapNamedFlexibleMemoryInternal";
    registry.register_with_arity(LIBRARY, "4h6F1LLbTiw", name, 5, map)
}

fn name_error(args: &dyn Args, address: u64) -> Option<u64> {
    if address == 0 {
        return Some(FAULT);
    }
    // Byte by byte: a short name may end where its mapping does.
    for offset in 0..NAME_BYTES {
        let mut byte = [0u8];
        if args.read_memory(address + offset, &mut byte).is_err() {
            return Some(FAULT);
        }
        if byte[0] == 0 {
            return None;
        }
    }
    Some(NAME_TOO_LONG)
}
