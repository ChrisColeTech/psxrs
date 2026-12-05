//! `sceKernelMtypeprotect(address, length, type, protection)`: a length of 0 is 0; a range that
//! holds a flexible page is EOPNOTSUPP and nothing changes; otherwise the range takes the
//! protection as `sceKernelMprotect` gives it. The type goes on the direct mappings of the range
//! on the console; only `sceKernelVirtualQuery` reports it, which is not implemented (it fails by
//! name), so no type is kept here yet.
//! reference-matched: rps5e `ps5hle/memory.rs:2211-2222,3115-3128` (measured there on 13.60:
//! all-flexible and direct-then-flexible ranges are EOPNOTSUPP; a range of holes only is 0).

use std::sync::Arc;

use crate::ps5_args::Rearranged;
use crate::startup_flexible::Mappings;
use crate::{Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const NAME: &str = "sceKernelMtypeprotect";
const MPROTECT: &str = "vSMAm3cxYTY";
const NOT_SUPPORTED: u64 = 0x8002_002d;
const PAGE: u64 = 0x4000;

/// With the flexible mappings, in a registry that has `sceKernelMprotect` (one without it, a
/// flexible-memory fixture alone, leaves this unregistered: a call fails by name).
pub(crate) fn register(registry: &mut Registry, flexible: Mappings) -> Result<(), RegistryError> {
    let Some(protect) = registry.function(LIBKERNEL, MPROTECT) else {
        return Ok(());
    };
    registry.register_with_arity(
        LIBKERNEL,
        "9bfdLIyuwCY",
        NAME,
        4,
        Arc::new(move |args| {
            let address = args.integer(0).unwrap_or(0);
            let length = args.integer(1).unwrap_or(0);
            if length == 0 {
                return Ok(Value::Integer(0));
            }
            if holds_flexible(&flexible, address, length)? {
                return Ok(Value::Integer(NOT_SUPPORTED));
            }
            let protection = args.integer(3).unwrap_or(0);
            let integers = [address, length, protection, 0, 0, 0];
            protect(&Rearranged {
                caller: args,
                integers,
            })
        }),
    )
}

/// Whether a flexible mapping overlaps the range's whole pages.
fn holds_flexible(flexible: &Mappings, address: u64, length: u64) -> Result<bool, RegistryError> {
    let start = address & !(PAGE - 1);
    let end = address.saturating_add(length).saturating_add(PAGE - 1) & !(PAGE - 1);
    let mapped = flexible
        .lock()
        .map_err(|_| RegistryError::new(NAME, "state", "lock poisoned"))?;
    Ok(mapped.range(..end).any(|(&at, &size)| at + size > start))
}
