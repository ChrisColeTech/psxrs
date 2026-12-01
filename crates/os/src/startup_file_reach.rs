//! `sceKernelCheckReachability`: whether a path names a file or a directory, 0 or ENOENT. A
//! null path is EINVAL, an empty one ENOENT and one longer than 255 bytes ENAMETOOLONG. Device
//! paths (`/dev/...`) are not served and fail by name, as in `sceKernelOpen`.
//! reference-matched: shadPS4Plus `kernel/file_system.cpp:661-674` (0 or ENOENT), AnyPS5-ps4
//! `libkernel/File/src/Stdio.cpp:1059-1068` (the argument checks and their order).

use std::sync::Arc;

use crate::startup_files::{INVALID, NOT_FOUND, read_path};
use crate::{Args, Registry, RegistryError, Value, Vfs};

const NAME: &str = "sceKernelCheckReachability";
const NAME_TOO_LONG: u64 = 0x8002_003f;
const LONGEST_PATH: usize = 255;

pub(crate) fn register(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libkernel",
        "uWyW3v98sU4",
        NAME,
        1,
        Arc::new(move |args| reachable(args, &vfs).map(Value::Integer)),
    )
}

fn reachable(args: &dyn Args, vfs: &Vfs) -> Result<u64, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    if address == 0 {
        return Ok(INVALID);
    }
    let guest = read_path(args, address, NAME)?;
    if guest.is_empty() {
        return Ok(NOT_FOUND);
    }
    if guest.len() > LONGEST_PATH {
        return Ok(NAME_TOO_LONG);
    }
    if guest.starts_with("/dev/") {
        let reason = "device files are not served";
        return Err(RegistryError::new(NAME, guest, reason));
    }
    Ok(vfs.node(&guest)?.map_or(NOT_FOUND, |_| 0))
}
