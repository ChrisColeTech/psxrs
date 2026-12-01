//! `sceKernelMprotect(address, length, protection)`: the range, its start rounded down and its
//! end up to 16 KiB pages, takes the protection, whatever mappings it crosses. Pages that are
//! not mapped are skipped, so a range with none is 0 too. A length of zero does nothing. Bits
//! outside `0x3f7` are dropped. A range that wraps is EINVAL. Both consoles share the NID.
//! reference-matched: rps5e `ps5hle/memory.rs:2158-2199,2935-2946` (skipped pages, dropped bits:
//! PS5 13.60), AnyPS5 and AnyPS5-ps4 `DirectMemory/Export.cpp` (`sceKernelMprotect`: the zero
//! length and the dropped bits, the same for both consoles), shadPS4Plus `kernel/memory.cpp:
//! 298-315` (rounding) and `core/memory.cpp:799-802` (skipped pages). shadPS4Plus alone answers
//! EINVAL for other bits, and rounds a zero length at an unaligned address up to a page.

use std::sync::Arc;

use super::{DIRECT_PAGE, ERROR_INVALID_ARGUMENT, LIBKERNEL};
use crate::{Args, Registry, RegistryError, Value};

const DEFINED: u32 = 0x3f7;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBKERNEL,
        "vSMAm3cxYTY",
        "sceKernelMprotect",
        3,
        Arc::new(|args| protect(args).map(Value::Integer)),
    )
}

fn protect(args: &dyn Args) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let length = args.integer(1).unwrap_or(0);
    let protection = args.integer(2).unwrap_or(0) as u32 & DEFINED;
    if length == 0 {
        return Ok(0);
    }
    let start = address & !(DIRECT_PAGE - 1);
    let end = address
        .checked_add(length)
        .and_then(|end| end.checked_next_multiple_of(DIRECT_PAGE));
    let Some(end) = end else {
        return Ok(ERROR_INVALID_ARGUMENT);
    };
    args.protect_memory(start, end - start, protection)?;
    Ok(0)
}
