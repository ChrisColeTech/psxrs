//! `sceKernelMlock(address, length)`: guest memory is never paged out here, so a lock only checks
//! the range. Its start is rounded down and its end up to 16 KiB pages; a range that wraps is
//! EINVAL, an empty one 0, and one with a page that is not committed ENOMEM.
//! reference-matched: rps5e `ps5hle/memory.rs:2980-2991` (the rounding, the answers).

use std::sync::Arc;

use super::{DIRECT_PAGE, ERROR_INVALID_ARGUMENT, LIBKERNEL};
use crate::{Args, Registry, RegistryError, Value};

const ERROR_NO_MEMORY: u64 = 0x8002_000c;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBKERNEL,
        "3k6kx-zOOSQ",
        "sceKernelMlock",
        2,
        Arc::new(|args| lock(args).map(Value::Integer)),
    )
}

fn lock(args: &dyn Args) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let length = args.integer(1).unwrap_or(0);
    let end = address
        .checked_add(length)
        .and_then(|end| end.checked_next_multiple_of(DIRECT_PAGE));
    let Some(end) = end else {
        return Ok(ERROR_INVALID_ARGUMENT);
    };
    let start = address & !(DIRECT_PAGE - 1);
    if start == end || args.is_mapped(start, end - start)? {
        return Ok(0);
    }
    Ok(ERROR_NO_MEMORY)
}
