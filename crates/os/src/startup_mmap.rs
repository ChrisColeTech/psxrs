//! POSIX `mmap` for anonymous memory: length and a fixed address are rounded and checked as the
//! kernel does (16 KiB pages), then the backend maps the range. It returns the address, or -1 with
//! `errno` EINVAL. A file-backed mapping (fd other than -1) has no VFS mapping yet and fails by name.
//! reference-matched: shadPS4Plus `src/core/libraries/kernel/memory.cpp:642-680,814`.

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const PAGE: u64 = 0x4000;
const FIXED: u64 = 0x10;
const EINVAL: u32 = 22;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        "libkernel",
        "BPE9s9vQQXo",
        "mmap",
        Arc::new(|args| {
            let address = args.integer(0).unwrap_or(0);
            let length = args.integer(1).unwrap_or(0);
            let protection = args.integer(2).unwrap_or(0) as u32;
            let flags = args.integer(3).unwrap_or(0) & 0xffff_ffff;
            let descriptor = args.integer(4).unwrap_or(0) as u32 as i32;
            let Some(size) = round(length) else {
                return failure(args);
            };
            if size == 0 || (flags & FIXED != 0 && address % PAGE != 0) {
                return failure(args);
            }
            if descriptor != -1 {
                return Err(RegistryError::new(
                    "Unimplemented",
                    "libkernel:BPE9s9vQQXo:mmap",
                    format!("file-backed mapping of descriptor {descriptor}"),
                ));
            }
            let hint =
                round(address).ok_or_else(|| RegistryError::new("mmap", "hint", "overflow"))?;
            let mapped = args.map_memory(hint, size, protection, flags, u64::MAX, PAGE)?;
            Ok(Value::Integer(mapped))
        }),
    )
}

fn round(value: u64) -> Option<u64> {
    value.checked_add(PAGE - 1).map(|value| value & !(PAGE - 1))
}

fn failure(args: &dyn Args) -> Result<Value, RegistryError> {
    if let Some(tcb) = args.thread_pointer() {
        args.write_memory(tcb + 0x30, &EINVAL.to_le_bytes())?;
    }
    Ok(Value::Integer(u64::MAX))
}
