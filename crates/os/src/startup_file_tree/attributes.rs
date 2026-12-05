//! `sceKernelChmod(path, mode)` and `sceKernelUtimes(path, times)` on a writable mount.
//! The host keeps one permission bit, so a mode with no write bit (`0222`) makes the file
//! read-only and any other makes it writable; the other bits have no host form and are not kept.
//! `times` is two `timeval`s (access, then change: seconds and microseconds, 16 bytes each) or
//! null for now. A null path is EFAULT, a missing one ENOENT, a mount that takes no writes EROFS
//! (as for this family's other changes), a microsecond count outside 0..1,000,000 EINVAL.
//! The times of a directory stop by name: the host's file-time call takes files only here.
//! reference-matched: rps5e `ps5hle/filesystem.rs:5059,5065` (both registered over libkernel's
//! `chmod`/`utimes`; its tests answer ENOENT for an empty path).

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{FAULT, LIBKERNEL};
use crate::mount_store::StoreError;
use crate::startup_file_store::answer;
use crate::startup_files::{INVALID, NOT_FOUND, READ_ONLY, read_path, refuse_unserved_write};
use crate::{Args, Registry, RegistryError, Value, Vfs};

const WRITE_BITS: u64 = 0o222;
const TIMEVAL: usize = 16;

type Change = fn(&dyn Args, &dyn crate::mount_store::Store, &str, &str) -> ChangeResult;
type ChangeResult = Result<Result<(), StoreError>, Value>;

pub(super) fn register(registry: &mut Registry, vfs: &Vfs) -> Result<(), RegistryError> {
    let changes: [(&str, &'static str, Change); 2] = [
        (
            "fgIsQ10xYVA",
            "sceKernelChmod",
            |args, store, relative, _| {
                let mode = args.integer(1).unwrap_or(0);
                Ok(store.set_writable(relative, mode & WRITE_BITS != 0))
            },
        ),
        (
            "0Cq8ipKr9n0",
            "sceKernelUtimes",
            |args, store, relative, _| {
                let times = times(args, args.integer(1).unwrap_or(0))?;
                Ok(store.set_times(relative, times))
            },
        ),
    ];
    for (nid, name, change) in changes {
        let vfs = vfs.clone();
        let function = move |args: &dyn Args| {
            let address = args.integer(0).unwrap_or(0);
            if address == 0 {
                return Ok(Value::Integer(FAULT));
            }
            let guest = read_path(args, address, name)?;
            let (mount, relative) = vfs.resolve(&guest)?;
            let Some(store) = mount.store() else {
                refuse_unserved_write(name, &guest)?;
                return Ok(Value::Integer(READ_ONLY));
            };
            if vfs.node(&guest)?.is_none() {
                return Ok(Value::Integer(NOT_FOUND));
            }
            match change(args, store, &relative, &guest) {
                Err(value) => Ok(value),
                Ok(Ok(())) => Ok(Value::Integer(0)),
                Ok(Err(StoreError::IsDirectory)) => Err(RegistryError::new(
                    name,
                    guest,
                    "the times of a directory are not carried",
                )),
                Ok(Err(error)) => answer(name, &guest, error),
            }
        };
        registry.register_with_arity(LIBKERNEL, nid, name, 2, Arc::new(function))?;
    }
    Ok(())
}

/// The access and change times at `at`, or now twice for a null pointer.
fn times(args: &dyn Args, at: u64) -> Result<[SystemTime; 2], Value> {
    if at == 0 {
        let now = SystemTime::now();
        return Ok([now, now]);
    }
    let mut raw = [0u8; 2 * TIMEVAL];
    if args.read_memory(at, &mut raw).is_err() {
        return Err(Value::Integer(FAULT));
    }
    let mut out = [UNIX_EPOCH; 2];
    for (index, time) in out.iter_mut().enumerate() {
        let field = |offset: usize| {
            let start = index * TIMEVAL + offset;
            i64::from_le_bytes(raw[start..start + 8].try_into().unwrap_or_default())
        };
        let (seconds, micros) = (field(0), field(8));
        if !(0..1_000_000).contains(&micros) {
            return Err(Value::Integer(INVALID));
        }
        let whole = Duration::from_secs(seconds.unsigned_abs());
        let second = if seconds >= 0 {
            UNIX_EPOCH + whole
        } else {
            UNIX_EPOCH - whole
        };
        *time = second + Duration::from_micros(micros as u64);
    }
    Ok(out)
}
