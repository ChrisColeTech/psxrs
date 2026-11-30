//! Writes to the guest's standard output and error: `sceKernelWrite`, `_write` and `write` on
//! descriptors 1 and 2 copy the guest's bytes to the host's standard error and return the count
//! (the console's stdout/stderr devices; shadPS4 logs them). Every other descriptor is EBADF: the
//! files this runtime opens are read-only `/app0` files, and descriptor 0 is input. The `sce`
//! form returns `0x80020000 | errno`, the POSIX forms -1 with the thread's errno set.
//! reference-matched: shadPS4Plus `kernel/file_system.cpp:287-322` (`write`, `posix_write`,
//! `sceKernelWrite`), the descriptor table's console devices at 0-2.

use std::io::Write;
use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const BAD_DESCRIPTOR: u64 = 9;
const SCE_ERROR: u64 = 0x8002_0000;
/// errno sits at the thread pointer + 0x30 (`startup_tls.rs`, `__error`).
const ERRNO_OFFSET: u64 = 0x30;
const PIECE: usize = 4096;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libkernel",
        "4wSze92BhLI",
        "sceKernelWrite",
        3,
        Arc::new(|args| {
            Ok(Value::Integer(match write(args)? {
                Ok(count) => count,
                Err(errno) => SCE_ERROR | errno,
            }))
        }),
    )?;
    for (library, nid, name) in [
        ("libkernel", "FxVZqBAA7ks", "_write"),
        ("libkernel", "FN4gaPmuFV8", "write"),
        ("libScePosix", "FN4gaPmuFV8", "write"),
    ] {
        registry.register_with_arity(
            library,
            nid,
            name,
            3,
            Arc::new(move |args| match write(args)? {
                Ok(count) => Ok(Value::Integer(count)),
                Err(errno) => {
                    let tcb = args.thread_pointer().ok_or_else(|| {
                        RegistryError::new(name, "errno", "thread pointer not initialized")
                    })?;
                    args.write_memory(tcb + ERRNO_OFFSET, &(errno as u32).to_le_bytes())?;
                    Ok(Value::Integer(u64::MAX))
                }
            }),
        )?;
    }
    Ok(())
}

/// The bytes written, or the errno.
fn write(args: &dyn Args) -> Result<Result<u64, u64>, RegistryError> {
    let descriptor = args.integer(0).unwrap_or(u64::MAX) as u32;
    let buffer = args.integer(1).unwrap_or(0);
    let length = args.integer(2).unwrap_or(0);
    if descriptor != 1 && descriptor != 2 {
        return Ok(Err(BAD_DESCRIPTOR));
    }
    let mut host = std::io::stderr().lock();
    let mut piece = [0u8; PIECE];
    let mut done = 0u64;
    while done < length {
        let size = (length - done).min(PIECE as u64) as usize;
        args.read_memory(buffer + done, &mut piece[..size])?;
        host.write_all(&piece[..size])
            .map_err(|error| RegistryError::new("write", "host stderr", error.to_string()))?;
        done += size as u64;
    }
    Ok(Ok(length))
}
