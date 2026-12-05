//! `sceKernelReserveVirtualRange(*inout, length, flags, alignment)`: address space with no memory
//! behind it, which later fixed mappings fill. Checks, in order: a null `inout` is EINVAL; a
//! length of 0 or not a multiple of 16 KiB is EINVAL; an alignment that is neither a power of two
//! nor a multiple of 16 KiB is EINVAL. With `MAP_FIXED` (0x10) the range starts at `*inout`,
//! which must be a non-zero multiple of 16 KiB (EINVAL); with `MAP_NO_OVERWRITE` (0x80) as well,
//! a range that overlaps a mapping or an earlier reservation is ENOMEM, and without it whatever
//! was mapped there is unmapped first. Without `MAP_FIXED` the hint is not kept: the range goes
//! wherever the backend has room (alignment 0 is 16 KiB), and none is ENOMEM. On success the
//! address is written to `*inout`.
//! reference-matched: rps5e `ps5hle/memory.rs:2250-2284,2826-2845` (the checks and their order,
//! the flags, a fixed range replacing what was there). rps5e searches upward from a non-fixed
//! hint; here the backend places it, as it places a mapping without an address.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::{DIRECT_PAGE, ERROR_BAD_ADDRESS, ERROR_INVALID_ARGUMENT, LIBKERNEL};
use crate::{Args, Registry, RegistryError, Value};

const NAME: &str = "sceKernelReserveVirtualRange";
const ERROR_NO_MEMORY: u64 = 0x8002_000c;
const MAP_FIXED: u64 = 0x10;
const MAP_NO_OVERWRITE: u64 = 0x80;

/// The reserved ranges, start to length.
type Reserved = Arc<Mutex<BTreeMap<u64, u64>>>;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let reserved = Reserved::default();
    registry.register_with_arity(
        LIBKERNEL,
        "7oxv3PPCumo",
        NAME,
        4,
        Arc::new(move |args| reserve(&reserved, args).map(Value::Integer)),
    )
}

fn reserve(reserved: &Reserved, args: &dyn Args) -> Result<u64, RegistryError> {
    let inout = args.integer(0).unwrap_or(0);
    let length = args.integer(1).unwrap_or(0);
    let flags = args.integer(2).unwrap_or(0) & 0xffff_ffff;
    let alignment = args.integer(3).unwrap_or(0);
    if inout == 0 || length == 0 || !length.is_multiple_of(DIRECT_PAGE) {
        return Ok(ERROR_INVALID_ARGUMENT);
    }
    if alignment != 0 && !alignment.is_power_of_two() && !alignment.is_multiple_of(DIRECT_PAGE) {
        return Ok(ERROR_INVALID_ARGUMENT);
    }
    let mut bytes = [0; 8];
    if args.read_memory(inout, &mut bytes).is_err() {
        return Ok(ERROR_BAD_ADDRESS);
    }
    let fixed = flags & MAP_FIXED != 0;
    let hint = u64::from_le_bytes(bytes);
    if fixed && (hint == 0 || !hint.is_multiple_of(DIRECT_PAGE)) {
        return Ok(ERROR_INVALID_ARGUMENT);
    }
    let Some(end) = hint.checked_add(length) else {
        return Ok(ERROR_INVALID_ARGUMENT);
    };
    let mut ranges = reserved
        .lock()
        .map_err(|_| RegistryError::new(NAME, "state", "lock poisoned"))?;
    let keep = fixed && flags & MAP_NO_OVERWRITE != 0;
    if keep
        && ranges
            .range(..end)
            .any(|(&start, &size)| start + size > hint)
    {
        return Ok(ERROR_NO_MEMORY);
    }
    if fixed && !keep {
        args.unmap_memory(hint, length)?;
    }
    let alignment = alignment.max(DIRECT_PAGE);
    let at = args.reserve_memory(if fixed { hint } else { 0 }, length, alignment, keep)?;
    if at == 0 || (fixed && at != hint) {
        return Ok(ERROR_NO_MEMORY);
    }
    ranges.retain(|&start, size| start >= at + length || start + *size <= at);
    ranges.insert(at, length);
    args.write_memory(inout, &at.to_le_bytes())?;
    Ok(0)
}
