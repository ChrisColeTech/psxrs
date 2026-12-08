//! Free space on the volume a host folder lives on (macOS: `statfs`).

use std::ffi::CString;
use std::path::Path;

use crate::RegistryError;

/// The bytes the current user may still write under `folder`.
pub(super) fn free_bytes(folder: &Path) -> Result<u64, RegistryError> {
    let path = folder.to_str().ok_or_else(|| {
        RegistryError::new("host disk", folder.display().to_string(), "non-UTF-8 path")
    })?;
    let name = CString::new(path)
        .map_err(|_| RegistryError::new("host disk", path.to_owned(), "interior NUL byte"))?;
    // SAFETY: `statfs` is plain data; all zero is a valid initial value.
    let mut info: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: `name` is NUL-terminated and outlives the call; `info` is a writable buffer.
    if unsafe { libc::statfs(name.as_ptr(), &mut info) } != 0 {
        return Err(RegistryError::new(
            "host disk",
            path.to_owned(),
            std::io::Error::last_os_error().to_string(),
        ));
    }
    // Free bytes the user may write: available blocks times the fundamental block size.
    Ok(info.f_bavail.saturating_mul(u64::from(info.f_bsize)))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// `/tmp` exists on this volume and reports positive free space.
    #[test]
    fn free_bytes_reports_a_positive_number() {
        let free = super::free_bytes(Path::new("/tmp")).expect("statfs on /tmp");
        assert!(free > 0);
    }
}
