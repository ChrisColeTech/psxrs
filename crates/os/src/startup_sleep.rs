//! Sleeps: `nanosleep` and `usleep` (libkernel and libScePosix), `sceKernelNanosleep` and
//! `sceKernelUsleep`. The calling guest thread blocks for the requested time on the host (each
//! import is served on its own host thread). No guest signal interrupts a sleep in this runtime, so
//! the remaining time written to `rmtp` is zero. A null request, a negative second count or a
//! nanosecond field outside `[0, 1e9)` is EINVAL.
//! reference-matched: shadPS4Plus `kernel/time.cpp:54-99,534-537,557-558`
//! (`posix_nanosleep_impl`: the EINVAL checks, the remainder written when `rmtp` is given;
//! `usleep` as `nanosleep` of the split microseconds), `time.h:30-33` (`OrbisKernelTimespec`) (`OrbisKernelTimespec` two
//! s64). Names byte-equal in rps5e `merged_exports.tsv`.

use std::sync::Arc;
use std::time::Duration;

use crate::registry::lifecycle::Lifecycle;
use crate::startup_time_zone::minus_one;
use crate::{Args, Registry, RegistryError, Value};

const SCE_ERROR: u64 = 0x8002_0000;
const INVALID: u64 = 22;
const FAULT: u64 = 14;
const NANOS_PER_SECOND: u64 = 1_000_000_000;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for library in ["libkernel", "libScePosix"] {
        let lifecycle = registry.lifecycle();
        registry.register_with_arity(
            library,
            "yS8U2TGCe1A",
            "nanosleep",
            2,
            Arc::new(move |args| match nanosleep(args, &lifecycle)? {
                Ok(()) => Ok(Value::Integer(0)),
                Err(errno) => minus_one(args, errno),
            }),
        )?;
        let lifecycle = registry.lifecycle();
        registry.register_with_arity(
            library,
            "QcteRwbsnV0",
            "usleep",
            1,
            Arc::new(move |args| {
                lifecycle.sleep(microseconds(args), "usleep")?;
                Ok(Value::Integer(0))
            }),
        )?;
        // It answers the seconds that are left, and no sleep here ends early.
        // reference-matched: shadPS4Plus `time.cpp:101-111`, rps5e `ps5hle/src/kernel.rs:
        // 289-292` (both count a u32 of seconds).
        let lifecycle = registry.lifecycle();
        registry.register_with_arity(
            library,
            "0wu33hunNdE",
            "sleep",
            1,
            Arc::new(move |args| {
                let seconds = args.integer(0).unwrap_or(0) & u64::from(u32::MAX);
                lifecycle.sleep(Duration::from_secs(seconds), "sleep")?;
                Ok(Value::Integer(0))
            }),
        )?;
    }
    let lifecycle = registry.lifecycle();
    registry.register_with_arity(
        "libkernel",
        "QvsZxomvUHs",
        "sceKernelNanosleep",
        2,
        Arc::new(move |args| {
            Ok(Value::Integer(match nanosleep(args, &lifecycle)? {
                Ok(()) => 0,
                Err(errno) => SCE_ERROR | errno,
            }))
        }),
    )?;
    let lifecycle = registry.lifecycle();
    registry.register_with_arity(
        "libkernel",
        "1jfXLRVzisc",
        "sceKernelUsleep",
        1,
        Arc::new(move |args| {
            lifecycle.sleep(microseconds(args), "sceKernelUsleep")?;
            Ok(Value::Integer(0))
        }),
    )
}

/// The microsecond count is a u32 argument.
fn microseconds(args: &dyn Args) -> Duration {
    Duration::from_micros(args.integer(0).unwrap_or(0) & u64::from(u32::MAX))
}

/// Sleeps for the timespec at argument 0 and writes a zero remainder to argument 1 if given.
fn nanosleep(args: &dyn Args, lifecycle: &Lifecycle) -> Result<Result<(), u64>, RegistryError> {
    let request = args.integer(0).unwrap_or(0);
    let remainder = args.integer(1).unwrap_or(0);
    if request == 0 {
        return Ok(Err(INVALID));
    }
    let mut bytes = [0u8; 16];
    if args.read_memory(request, &mut bytes).is_err() {
        return Ok(Err(FAULT));
    }
    let seconds = i64::from_le_bytes(bytes[..8].try_into().unwrap_or_default());
    let nanos = i64::from_le_bytes(bytes[8..].try_into().unwrap_or_default());
    let (Ok(seconds), Ok(nanos)) = (u64::try_from(seconds), u64::try_from(nanos)) else {
        return Ok(Err(INVALID));
    };
    if nanos >= NANOS_PER_SECOND {
        return Ok(Err(INVALID));
    }
    lifecycle.sleep(Duration::new(seconds, nanos as u32), "nanosleep")?;
    if remainder != 0 && args.write_memory(remainder, &[0; 16]).is_err() {
        return Ok(Err(FAULT));
    }
    Ok(Ok(()))
}
