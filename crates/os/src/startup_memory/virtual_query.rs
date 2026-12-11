//! `sceKernelVirtualQuery(address, flags, info *, info size)`: the mapping that holds an
//! address (flags 0), or with flag 1 the first at or after it. `info` (72 bytes) gets its
//! start, end, physical offset, protection (as `sceKernelQueryMemoryProtection` reports it:
//! each write bit with its read bit), memory type, then one byte of flags (bit 1 direct, bit 4
//! committed) and the name from byte 33. A null info, a size other than 72 or other flags is
//! EINVAL; an address no mapping holds is EACCES.
//!
//! psxrs records the direct mappings it makes (`DirectMemory::mappings`, their types in the
//! allocations), and they are answered. An address another kind of mapping holds (flexible
//! memory, the image, a stack), or a search with flag 1 past what is recorded, stops by name:
//! answering it would describe memory that this table does not know.
//!
//! reference-matched: rps5e `ps5hle/memory.rs:3134-3170` (the checks and their order, the
//! layout, the flag bits after the type, the name at 33).

use std::sync::Arc;

use super::{DirectMemory, ERROR_INVALID_ARGUMENT, LIBKERNEL};
use crate::{Args, Registry, RegistryError, Value};

const NAME: &str = "sceKernelVirtualQuery";
const ERROR_ACCESS: u64 = 0x8002_000d;
const INFO_BYTES: u64 = 0x48;
const FIND_NEXT: u64 = 1;
const DIRECT: u8 = 1 << 1;
const COMMITTED: u8 = 1 << 4;

pub(super) fn register(registry: &mut Registry, memory: DirectMemory) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBKERNEL,
        "rVjRvHJ0X6c",
        NAME,
        4,
        Arc::new(move |args| query(&memory, args).map(Value::Integer)),
    )
}

fn query(memory: &DirectMemory, args: &dyn Args) -> Result<u64, RegistryError> {
    let value = |index| args.integer(index).unwrap_or(0);
    let (address, flags, info, size) = (value(0), value(1) & 0xffff_ffff, value(2), value(3));
    if info == 0 || size != INFO_BYTES || flags > FIND_NEXT {
        return Ok(ERROR_INVALID_ARGUMENT);
    }
    // A gfx-tagged address names the same pages at the tag; query the CPU range and report it at
    // the address the guest asked about (`crate::gfx`).
    let (probe, shift) = match crate::gfx::resolve(args, address, 1, false)? {
        Some(low) => (low, crate::gfx::TAG),
        None => (address, 0),
    };
    let poisoned = || RegistryError::new(NAME, "state", "lock poisoned");
    let found = {
        let mappings = memory.mappings.lock().map_err(|_| poisoned())?;
        let mut held = mappings.range(..=probe).next_back();
        held = held.filter(|(start, (length, _))| probe < *start + length);
        held.map(|(&start, &(length, physical))| (start, length, physical))
    };
    let Some((start, length, physical)) = found else {
        let mapped = args.memory_protection(probe)?.is_some();
        if flags == FIND_NEXT || mapped {
            let detail = format!(
                "{probe:#x} (flags {flags}, query {address:#x}) is not a direct mapping psxrs \
                 records; flexible memory, the image and stacks are not described yet"
            );
            return Err(RegistryError::new("Unimplemented", NAME, detail));
        }
        return Ok(ERROR_ACCESS);
    };
    let memory_type = {
        let allocations = memory.allocations.lock().map_err(|_| poisoned())?;
        let held = allocations.range(..=physical).next_back();
        held.filter(|(at, (bytes, _))| physical < *at + bytes)
            .map_or(0, |(_, &(_, kind))| kind)
    };
    let protection = args.memory_protection(probe)?.unwrap_or(0);
    let mut bytes = [0u8; INFO_BYTES as usize];
    bytes[..8].copy_from_slice(&(start + shift).to_le_bytes());
    bytes[8..16].copy_from_slice(&(start + length + shift).to_le_bytes());
    bytes[16..24].copy_from_slice(&physical.to_le_bytes());
    bytes[24..28].copy_from_slice(&protection.to_le_bytes());
    bytes[28..32].copy_from_slice(&memory_type.to_le_bytes());
    bytes[32] = DIRECT | COMMITTED;
    args.write_memory(info, &bytes)?;
    Ok(0)
}
