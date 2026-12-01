//! Writes on the descriptors `startup_files` opens: `sceKernelWrite`, `_write` and `write`
//! (descriptors 1 and 2 stay the console's, `startup_console_write.rs`), `sceKernelPwrite`
//! (at an offset, the file position kept), `sceKernelFtruncate` and `sceKernelFsync`. A
//! descriptor that was not opened for writing, a directory, or one that is not open is EBADF;
//! a negative offset or length EINVAL. The `sce` forms return `0x80020000 | errno`, the POSIX
//! forms -1 with the thread's errno set.
//! reference-matched: shadPS4Plus `kernel/file_system.cpp:287-322` (write), `:743-763`
//! (ftruncate), `:904-915` (fsync), `:1045-1066` (pwrite).

use std::sync::Arc;

use crate::mount_store::FileStore;
use crate::startup_files::{Entry, FileTable};
use crate::{Args, HostFunction, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const SCE_ERROR: u64 = 0x8002_0000;
const BAD_DESCRIPTOR: u64 = 9;
const INVALID: u64 = 22;
/// errno sits at the thread pointer + 0x30 (`startup_tls.rs`, `__error`).
const ERRNO_OFFSET: u64 = 0x30;
const PIECE: usize = 65_536;
/// The first descriptor that is a file: 0-2 are the console's.
const FIRST_FILE: u64 = 3;

/// A count or an errno.
type Outcome = Result<Result<u64, u64>, RegistryError>;

pub(crate) fn register(registry: &mut Registry, table: FileTable) -> Result<(), RegistryError> {
    for (library, nid, name, posix) in [
        (LIBKERNEL, "4wSze92BhLI", "sceKernelWrite", false),
        (LIBKERNEL, "FxVZqBAA7ks", "_write", true),
        (LIBKERNEL, "FN4gaPmuFV8", "write", true),
        ("libScePosix", "FN4gaPmuFV8", "write", true),
    ] {
        let table = table.clone();
        // A registry without the console's writes has nothing to extend.
        registry.wrap(library, nid, |console: HostFunction| {
            Arc::new(move |args| {
                if args.integer(0).unwrap_or(u64::MAX) & 0xffff_ffff < FIRST_FILE {
                    return console(args);
                }
                let outcome = write(args, &table, false, name)?;
                finish(args, name, posix, outcome)
            })
        });
    }
    let pwrite = table.clone();
    registry.register_with_arity(
        LIBKERNEL,
        "nKWi-N2HBV4",
        "sceKernelPwrite",
        4,
        Arc::new(move |args| {
            let outcome = write(args, &pwrite, true, "sceKernelPwrite")?;
            finish(args, "sceKernelPwrite", false, outcome)
        }),
    )?;
    let truncate = table.clone();
    registry.register_with_arity(
        LIBKERNEL,
        "VW3TVZiM4-E",
        "sceKernelFtruncate",
        2,
        Arc::new(move |args| {
            const NAME: &str = "sceKernelFtruncate";
            let length = args.integer(1).unwrap_or(0) as i64;
            let outcome = store(args, &truncate, NAME, |file| {
                if length < 0 {
                    return Ok(Err(INVALID));
                }
                file.set_len(length as u64).map(|()| Ok(0))
            })?;
            finish(args, NAME, false, outcome)
        }),
    )?;
    registry.register_with_arity(
        LIBKERNEL,
        "fTx66l5iWIA",
        "sceKernelFsync",
        1,
        Arc::new(move |args| {
            const NAME: &str = "sceKernelFsync";
            let outcome = store(args, &table, NAME, |file| file.sync().map(|()| Ok(0)))?;
            finish(args, NAME, false, outcome)
        }),
    )
}

fn finish(
    args: &dyn Args,
    name: &'static str,
    posix: bool,
    outcome: Result<u64, u64>,
) -> HostResult {
    match (outcome, posix) {
        (Ok(count), _) => Ok(Value::Integer(count)),
        (Err(errno), false) => Ok(Value::Integer(SCE_ERROR | errno)),
        (Err(errno), true) => {
            let tcb = args.thread_pointer().ok_or_else(|| {
                RegistryError::new(name, "errno", "thread pointer not initialized")
            })?;
            args.write_memory(tcb + ERRNO_OFFSET, &(errno as u32).to_le_bytes())?;
            Ok(Value::Integer(u64::MAX))
        }
    }
}

type HostResult = Result<Value, RegistryError>;

/// Runs `action` on the write side of the descriptor in argument 0.
fn store(
    args: &dyn Args,
    table: &FileTable,
    name: &'static str,
    action: impl FnOnce(&mut dyn FileStore) -> Result<Result<u64, u64>, String>,
) -> Outcome {
    let descriptor = args.integer(0).unwrap_or(u64::MAX) as u32;
    let mut files = table.lock(name)?;
    let Some(Entry::File { source, .. }) = files.get_mut(&descriptor) else {
        return Ok(Err(BAD_DESCRIPTOR));
    };
    let Some(file) = source.store() else {
        return Ok(Err(BAD_DESCRIPTOR));
    };
    action(file).map_err(|error| RegistryError::new(name, "file", error))
}

/// Copies the guest's bytes into the file, from the descriptor's position or (`positioned`)
/// from argument 3.
fn write(args: &dyn Args, table: &FileTable, positioned: bool, name: &'static str) -> Outcome {
    let descriptor = args.integer(0).unwrap_or(u64::MAX) as u32;
    let (buffer, length) = (args.integer(1).unwrap_or(0), args.integer(2).unwrap_or(0));
    let mut files = table.lock(name)?;
    let Some(Entry::File { source, position }) = files.get_mut(&descriptor) else {
        return Ok(Err(BAD_DESCRIPTOR));
    };
    let Some(file) = source.store() else {
        return Ok(Err(BAD_DESCRIPTOR));
    };
    let offset = args.integer(3).unwrap_or(0) as i64;
    if positioned && offset < 0 {
        return Ok(Err(INVALID));
    }
    let mut at = if positioned { offset as u64 } else { *position };
    let mut piece = vec![0u8; PIECE.min(length as usize)];
    let mut done = 0u64;
    while done < length {
        let size = (length - done).min(PIECE as u64) as usize;
        args.read_memory(buffer + done, &mut piece[..size])?;
        at = file
            .write_at(at, &piece[..size])
            .map_err(|error| RegistryError::new(name, "file", error))?;
        done += size as u64;
    }
    if !positioned {
        *position = at;
    }
    Ok(Ok(length))
}
