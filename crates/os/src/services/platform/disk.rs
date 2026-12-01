//! Free space on the volume a host folder lives on.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

use crate::RegistryError;

/// The bytes the current user may still write under `folder` (which must exist).
pub(super) fn free_bytes(folder: &Path) -> Result<u64, RegistryError> {
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0u64;
    // SAFETY: `wide` is a NUL-terminated path that outlives the call, `available` is valid
    // for the write, and the two totals are not asked for.
    let done = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if done == 0 {
        let error = std::io::Error::last_os_error().to_string();
        let folder = folder.display().to_string();
        return Err(RegistryError::new("host disk", folder, error));
    }
    Ok(available)
}
