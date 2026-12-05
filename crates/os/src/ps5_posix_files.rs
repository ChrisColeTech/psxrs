//! The POSIX names of libkernel's file calls and of `nanosleep`, which a PS5 title's libc and
//! middleware import directly: `_open`, `open`, `_read`, `_close`, `close`, `lseek`, `stat`,
//! `fstat`, `ftruncate`, `unlink`, `_nanosleep`. Each
//! runs the registered `sceKernel*` function; where that returns `0x80020000 | errno`, the POSIX
//! form returns -1 and sets the thread's errno. An alias is registered only when its libkernel
//! function is (the file calls exist only for a run that serves `/app0`), so call this after
//! the file family.
//! reference-matched: the console exports each POSIX NID from libkernel and libScePosix with
//! the same body as the `sce` form (shadPS4Plus `kernel/file_system.cpp`: `posix_open` /
//! `sceKernelOpen`, `posix_read`, `posix_close`, `posix_lseek`, `posix_stat`; rps5e
//! `ps5hle/filesystem.rs:4994-5028` pairs each `sce` callback with its POSIX one, and
//! `kernel.rs:732` registers `nanosleep` and `_nanosleep` on one callback).

use std::sync::Arc;

use crate::startup_time_zone::minus_one;
use crate::{Args, HostFunction, Registry, RegistryError, Value};

const KERNEL: &str = "libkernel";
const POSIX: &str = "libScePosix";
const SCE_ERROR: u64 = 0x8002_0000;
const SCE_ERROR_MASK: u64 = 0xffff_0000;
const PATH_BYTES: u64 = 256;
/// libkernel's `sceKernelClose`.
const CLOSE: &str = "UK2Tl2DWUns";

/// (POSIX NID, POSIX name, the libkernel NID whose work it is, whether that one returns the
/// `sce` error form).
const ALIASES: &[(&str, &str, &str, bool)] = &[
    ("6c3rCVE-fTU", "_open", "1G3lF1Gg1k8", true),
    ("DRuBt2pvICk", "_read", "Cg4srZ6TKbU", true),
    ("NNtFaKJbPt0", "_close", "UK2Tl2DWUns", true),
    ("Oy6IpwgtYOk", "lseek", "oib76F-12fk", true),
    ("E6ao34wPw+U", "stat", "eV9wAD2riIA", true),
    ("wuCroIGjt2g", "open", "1G3lF1Gg1k8", true),
    ("bY-PO6JhzhQ", "close", "UK2Tl2DWUns", true),
    ("mqQMh1zPPT8", "fstat", "kBwCPsYX-m4", true),
    ("ih4CD9-gghM", "ftruncate", "VW3TVZiM4-E", true),
    ("VAzswvTOCzI", "unlink", "AUXVxWeJU-A", true),
    ("NhpspxdjEKU", "_nanosleep", "yS8U2TGCe1A", false),
];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for &(nid, name, kernel, sce_form) in ALIASES {
        let Some(inner) = registry.function(KERNEL, kernel) else {
            continue;
        };
        for library in [KERNEL, POSIX] {
            if !registry.contains(library, nid) {
                let mut function = if sce_form {
                    posix_form(Arc::clone(&inner))
                } else {
                    Arc::clone(&inner)
                };
                if kernel == CLOSE {
                    function = sockets_first(registry, function);
                }
                registry.register(library, nid, name, function)?;
            }
        }
    }
    Ok(())
}

/// Adds what a refused path holds to its error: the bytes of the first argument up to its
/// terminator (at most `PATH_BYTES`), escaped, since a path that is not text cannot be printed.
fn with_path(args: &dyn Args, mut error: RegistryError) -> RegistryError {
    if error.import == "path" {
        let address = args.integer(0).unwrap_or(0);
        let bytes: Vec<u8> = (0..PATH_BYTES)
            .map_while(|offset| {
                let mut byte = [0];
                args.read_memory(address + offset, &mut byte).ok()?;
                (byte[0] != 0).then_some(byte[0])
            })
            .collect();
        error.detail = format!("{}: \"{}\"", error.detail, bytes.escape_ascii());
    }
    error
}

/// `close` of a descriptor the socket table holds closes the socket (one descriptor space on
/// the console); any other goes to the file close `files`.
fn sockets_first(registry: &Registry, files: HostFunction) -> HostFunction {
    let Some(sockets) = registry.function(crate::net_sockets::INTERNAL, crate::net_sockets::CLOSE)
    else {
        return files;
    };
    Arc::new(move |args: &dyn Args| match sockets(args)? {
        Value::Integer(1) => Ok(Value::Integer(0)),
        _ => files(args),
    })
}

/// `inner`, a function of the `sce` form, as its POSIX form.
pub(crate) fn posix_form(inner: HostFunction) -> HostFunction {
    Arc::new(move |args: &dyn Args| {
        let result = inner(args).map_err(|error| with_path(args, error))?;
        match result {
            Value::Integer(value) if value & SCE_ERROR_MASK == SCE_ERROR => {
                minus_one(args, value & !SCE_ERROR_MASK)
            }
            other => Ok(other),
        }
    })
}
