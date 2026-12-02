//! `sceKernelGetModuleInfoForUnwind(address, flags, info)` and libSceSysmodule's name for it:
//! where the module that holds an address keeps its unwind records, which libc's unwinder asks
//! for at every frame of a C++ throw. The 304-byte answer: its size, the module's name at 8
//! (256 bytes), the unwind header at 264, the records at 272 and their size at 280, and the
//! start and length of the module's segments at 288 and 296.
//!
//! Flags of 3 or more are EINVAL and clear the structure; a null one is EFAULT; one whose size
//! field (read first) is under 304 is EINVAL; an address outside every module is ESRCH.
//! reference-matched: rps5e `ps5hle/modules.rs:37-39,665-676,702-747,899-900`. The reference
//! also answers for its own host code between guest frames; here no host frame is on a guest
//! stack, so every address outside the modules is ESRCH.

use std::sync::Arc;

use crate::{Args, ModuleRecord, Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const NO_SUCH: u64 = 0x8002_0003;
const BYTES: usize = 0x130;
const NAME_BYTES: usize = 256;
const FLAGS_END: i32 = 3;

pub(super) fn register(
    registry: &mut Registry,
    modules: &Arc<Vec<ModuleRecord>>,
) -> Result<(), RegistryError> {
    for (library, nid, name) in [
        (
            "libkernel",
            "RpQJJVKTiFM",
            "sceKernelGetModuleInfoForUnwind",
        ),
        (
            "libSceSysmodule",
            "4fU5yvOkVG4",
            "sceSysmoduleGetModuleInfoForUnwind",
        ),
    ] {
        let modules = Arc::clone(modules);
        registry.register_with_arity(
            library,
            nid,
            name,
            3,
            Arc::new(move |args| query(args, &modules).map(Value::Integer)),
        )?;
    }
    Ok(())
}

fn query(args: &dyn Args, modules: &[ModuleRecord]) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    let flags = args.integer(1).unwrap_or(0) as u32 as i32;
    let output = args.integer(2).unwrap_or(0);
    if flags >= FLAGS_END {
        if output != 0 {
            args.write_memory(output, &[0; BYTES])?;
        }
        return Ok(INVALID);
    }
    let mut size = [0; 8];
    if output == 0 || args.read_memory(output, &mut size).is_err() {
        return Ok(FAULT);
    }
    if u64::from_le_bytes(size) < BYTES as u64 {
        return Ok(INVALID);
    }
    let mut loaded = modules.iter().filter(|module| module.gate.is_open());
    let found = loaded.find_map(|module| {
        let (start, end) = extent(module)?;
        (start..end)
            .contains(&address)
            .then_some((module, start, end))
    });
    let Some((module, start, end)) = found else {
        return Ok(NO_SUCH);
    };
    let mut bytes = [0u8; BYTES];
    let name = module.name.as_bytes();
    let length = name.len().min(NAME_BYTES - 1);
    bytes[8..8 + length].copy_from_slice(&name[..length]);
    let (header, _, records, records_size) = module.eh_frame.unwrap_or_default();
    for (offset, value) in [
        (0, BYTES as u64),
        (0x108, header),
        (0x110, records),
        (0x118, u64::from(records_size)),
        (0x120, start),
        (0x128, end - start),
    ] {
        bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    args.write_memory(output, &bytes)?;
    Ok(0)
}

/// The module's mapped range: its first segment's start to its last one's end.
fn extent(module: &ModuleRecord) -> Option<(u64, u64)> {
    let segments = module.segments.iter();
    let start = segments.clone().map(|segment| segment.0).min()?;
    let end = segments
        .map(|segment| segment.0.saturating_add(segment.1))
        .max()?;
    Some((start, end))
}
