//! libkernel calls a PS5 title's own libc makes:
//!
//! - `sceKernelInternalMemoryGetModuleSegmentInfo(out)`: libkernel's text as `{address, size}`
//!   (AnyPS5 `libkernel/Module/src/ModuleInfo.cpp:655-669`, over
//!   `sceKernelGetLibkernelTextLocation`). psxrs's libkernel is host code with no text in guest
//!   memory, so the range is empty: `{0, 0}`. rps5e (`ps5hle/modules.rs:791-805`) answers the
//!   main module's executable segment instead; AnyPS5's names the call it is made from, so psxrs
//!   takes its meaning. A null `out` stops by name (AnyPS5 throws).
//! - `__elf_phdr_match_addr(info, address)`: 1 when `address` (and the pointer stored there)
//!   lies in an executable segment of the module info's segment table (`ModuleInfoEx`: four
//!   16-byte segments from +352, the count at +416), else 0 (AnyPS5
//!   `libkernel/Module/src/Module.cpp:373-391`, which reads the table, not a handle).
//! - `__pthread_cxa_finalize(info)`: FreeBSD libthr drops the `pthread_atfork` handlers of an
//!   object being finalized; psxrs keeps no `atfork` handlers (none is registered), so there is
//!   nothing to drop.
//! - `sceKernelDebugWriteCppExceptionInfo(exception, _, type, what)`: an uncaught C++
//!   exception's type and message, which the console keeps for its core dump; psxrs writes them
//!   to the run's log (AnyPS5 `libkernel/System/src/Coredump.cpp:52-60`). 0.
//! - `getrusage(who, usage)`: FreeBSD's 144-byte `struct rusage`; who 0 is the process, 1 the
//!   calling thread (the host's CPU times), -1 the children (zeros: none exist). The other
//!   fields have no host count and read 0. Another `who` EINVAL, a null `usage` EFAULT, as -1
//!   and errno (AnyPS5 `libkernel/System/src/Process.cpp:1265-1310`).

use std::sync::Arc;
use std::time::Duration;

use crate::services::platform::cpu_times;
use crate::startup_time_zone::minus_one;
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libkernel";
const SEGMENTS_AT: u64 = 352;
const SEGMENT_BYTES: usize = 16;
const SEGMENTS: usize = 4;
const EXECUTE: u32 = 4;
const RUSAGE_BYTES: usize = 144;
const EINVAL: u64 = 22;
const EFAULT: u64 = 14;
const TEXT_BYTES: u64 = 0x400;

type Call = fn(&dyn Args) -> Result<Value, RegistryError>;

const CALLS: &[(&str, &str, usize, Call)] = &[
    (
        "-YTW+qXc3CQ",
        "sceKernelInternalMemoryGetModuleSegmentInfo",
        1,
        |args| {
            let out = args.integer(0).unwrap_or(0);
            if out == 0 {
                let name = "sceKernelInternalMemoryGetModuleSegmentInfo";
                return Err(RegistryError::new(name, "out", "null"));
            }
            args.write_memory(out, &[0u8; 16])?;
            Ok(Value::Integer(0))
        },
    ),
    ("Fjc4-n1+y2g", "__elf_phdr_match_addr", 2, phdr_match),
    ("kbw4UHHSYy0", "__pthread_cxa_finalize", 1, |_| {
        Ok(Value::Integer(0))
    }),
    (
        "cfwBSQyr5Ys",
        "sceKernelDebugWriteCppExceptionInfo",
        4,
        |args| {
            let text = |index| {
                crate::net_sockets::read_text(args, args.integer(index).unwrap_or(0), TEXT_BYTES)
            };
            let exception = args.integer(0).unwrap_or(0);
            let (kind, what) = (text(2), text(3));
            eprintln!("guest uncaught C++ exception {exception:#x} of type {kind}, what(): {what}");
            Ok(Value::Integer(0))
        },
    ),
    ("hHlZQUnlxSM", "getrusage", 2, rusage),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for &(nid, name, arity, call) in CALLS {
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(call))?;
    }
    Ok(())
}

fn phdr_match(args: &dyn Args) -> Result<Value, RegistryError> {
    let (info, address) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if info == 0 {
        return Err(RegistryError::new("__elf_phdr_match_addr", "info", "null"));
    }
    let mut table = [0u8; SEGMENTS * SEGMENT_BYTES + 4];
    args.read_memory(info + SEGMENTS_AT, &mut table)?;
    let count = u32::from_le_bytes(
        table[SEGMENTS * SEGMENT_BYTES..]
            .try_into()
            .unwrap_or_default(),
    );
    let pointer = 8u64;
    let inside = table
        .as_chunks::<SEGMENT_BYTES>()
        .0
        .iter()
        .take(count as usize)
        .any(|segment| {
            let start = u64::from_le_bytes(segment[..8].try_into().unwrap_or_default());
            let size = u64::from(u32::from_le_bytes(
                segment[8..12].try_into().unwrap_or_default(),
            ));
            let protection = u32::from_le_bytes(segment[12..].try_into().unwrap_or_default());
            protection & EXECUTE != 0
                && size >= pointer
                && address >= start
                && address - start <= size - pointer
        });
    Ok(Value::Integer(u64::from(inside)))
}

fn rusage(args: &dyn Args) -> Result<Value, RegistryError> {
    let (who, out) = (
        args.integer(0).unwrap_or(0) as u32 as i32,
        args.integer(1).unwrap_or(0),
    );
    if !(-1..=1).contains(&who) {
        return minus_one(args, EINVAL);
    }
    if out == 0 {
        return minus_one(args, EFAULT);
    }
    let [user, system] = if who == -1 {
        [Duration::ZERO; 2]
    } else {
        cpu_times(who == 1)?
    };
    let mut bytes = [0u8; RUSAGE_BYTES];
    for (index, time) in [user, system].iter().enumerate() {
        let at = index * 16;
        bytes[at..at + 8].copy_from_slice(&time.as_secs().to_le_bytes());
        bytes[at + 8..at + 16].copy_from_slice(&u64::from(time.subsec_micros()).to_le_bytes());
    }
    if args.write_memory(out, &bytes).is_err() {
        return minus_one(args, EFAULT);
    }
    Ok(Value::Integer(0))
}
