//! `sceKernelDirectMemoryQuery(offset, flags, info, size)`: which allocation holds a physical
//! offset, or with flag 1 the first one at or after it. `info` gets its start, its end and its
//! memory type; allocations of the same type that follow without a gap extend the end. No
//! such allocation, and an offset past the direct memory, is EACCES.
//! reference-matched: shadPS4Plus `core/memory.cpp:928-961` (the search, the end, EACCES),
//! `kernel/memory.h:55-59` (the record); rps5e `ps5hle/memory.rs:2604-2647` (a negative offset,
//! other flags, a null record or a size of 0 is EINVAL; at most 24 bytes are written). With
//! flag 1 and nothing left, rps5e describes the memory's end (a PS5); this follows shadPS4Plus.

use std::sync::Arc;

use super::{DirectMemory, ERROR_BAD_ADDRESS, ERROR_INVALID_ARGUMENT, LIBKERNEL};
use crate::{Args, Registry, RegistryError, Value};

const NAME: &str = "sceKernelDirectMemoryQuery";
const ERROR_ACCESS: u64 = 0x8002_000d;
const FIND_NEXT: u32 = 1;
/// `SceKernelDirectMemoryQueryInfo`: start, end, type, padding.
const INFO_BYTES: usize = 24;

pub(super) fn register(registry: &mut Registry, memory: DirectMemory) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBKERNEL,
        "BHouLQzh0X0",
        NAME,
        4,
        Arc::new(move |args| query(&memory, args).map(Value::Integer)),
    )
}

fn query(memory: &DirectMemory, args: &dyn Args) -> Result<u64, RegistryError> {
    let offset = args.integer(0).unwrap_or(0);
    let flags = args.integer(1).unwrap_or(0) as u32;
    let output = args.integer(2).unwrap_or(0);
    let size = args.integer(3).unwrap_or(0);
    if (offset as i64) < 0 || flags > FIND_NEXT || output == 0 || size == 0 {
        return Ok(ERROR_INVALID_ARGUMENT);
    }
    if offset >= memory.size {
        return Ok(ERROR_ACCESS);
    }
    let allocations = memory
        .allocations
        .lock()
        .map_err(|_| RegistryError::new(NAME, "state", "lock poisoned"))?;
    let mut rest = allocations
        .iter()
        .map(|(&start, &(length, kind))| (start, start + length, kind))
        .skip_while(|&(_, end, _)| end <= offset);
    let found = rest
        .next()
        .filter(|&(start, _, _)| start <= offset || flags == FIND_NEXT);
    let Some((start, mut end, kind)) = found else {
        return Ok(ERROR_ACCESS);
    };
    for (next, next_end, next_kind) in rest {
        if next != end || next_kind != kind {
            break;
        }
        end = next_end;
    }
    let mut info = [0; INFO_BYTES];
    info[..8].copy_from_slice(&start.to_le_bytes());
    info[8..16].copy_from_slice(&end.to_le_bytes());
    info[16..20].copy_from_slice(&kind.to_le_bytes());
    let length = usize::try_from(size).map_or(INFO_BYTES, |size| size.min(INFO_BYTES));
    Ok(match args.write_memory(output, &info[..length]) {
        Ok(()) => 0,
        Err(_) => ERROR_BAD_ADDRESS,
    })
}
