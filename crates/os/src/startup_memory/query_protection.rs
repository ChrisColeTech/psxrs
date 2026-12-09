//! `sceKernelQueryMemoryProtection(address, *start, *end, *prot)`: the recorded range that holds
//! the address and its Orbis protection. An address no range holds but that is mapped stops by
//! name (this table describes neither flexible memory, nor the image, nor stacks); an address
//! nothing maps is EACCES.
//!
//! A gfx-tagged address (`crate::gfx`) is resolved to the CPU range its low 40 bits name first,
//! and the range that holds it is reported at the tagged address: the console's user area maps
//! the same pages there, so a query on the alias is answered, while a tagged address whose low
//! range is uncommitted or CPU-unmapped is EACCES like any unmapped address. Second Son imports
//! this function; a tagged pointer's answer is what tells the title whether a gfx address may be
//! used as a CPU pointer.
//! reference-matched: shadPS4 `kernel/memory.cpp:424-427` (the query) and `ToOrbisError` (EACCES
//! for an unmapped address); the export `WFcfL2lzido`.

use std::sync::Arc;

use super::LIBKERNEL;
use crate::{Args, Registry, RegistryError, Value};

const NAME: &str = "sceKernelQueryMemoryProtection";
const ERROR_ACCESS: u64 = 0x8002_000d;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBKERNEL,
        "WFcfL2lzido",
        NAME,
        4,
        Arc::new(|args| query(args).map(Value::Integer)),
    )
}

fn query(args: &dyn Args) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let probe = crate::gfx::resolve(args, address, 1, false)?;
    let (probe, shift) = probe.map_or((address, 0), |low| (low, crate::gfx::TAG));
    if let Some((start, end, protection)) = args.memory_region(probe)? {
        args.write_memory(args.integer(1).unwrap_or(0), &(start + shift).to_le_bytes())?;
        args.write_memory(args.integer(2).unwrap_or(0), &(end + shift).to_le_bytes())?;
        args.write_memory(args.integer(3).unwrap_or(0), &protection.to_le_bytes())?;
        return Ok(0);
    }
    // fallthrough: an address no recorded range holds.
    if args.memory_protection(probe)?.is_some() || args.is_mapped(probe, 1)? {
        let detail = format!(
            "{probe:#x} is mapped but is not a range this table describes (query {address:#x})"
        );
        return Err(RegistryError::new("Unimplemented", NAME, detail));
    }
    Ok(ERROR_ACCESS)
}
