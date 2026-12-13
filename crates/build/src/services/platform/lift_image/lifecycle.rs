//! Detect the runner contract without calling into an unprepared image.
//! The import-only ABI has no hook. A legacy lx_hook interprets every
//! nonzero answer as resume and must never receive the new stop answer.

use super::super::{LiftImage, last_error};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

impl LiftImage {
    pub(crate) fn lifecycle_v2(&self, path: &Path) -> Result<bool, String> {
        let name = CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        // SAFETY: the path is nul-terminated. NOLOAD takes another reference
        // to the image held by LiftImage::open, without loading a new one.
        let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOLOAD | libc::RTLD_NOW) };
        if handle.is_null() {
            return Err(last_error());
        }
        // SAFETY: only compare symbol addresses from this live handle. Release
        // the extra reference, leaving the original open for the run.
        let (entry, hook, versioned) = unsafe {
            let entry = libc::dlsym(handle, c"lx_runner_run".as_ptr());
            let hook = libc::dlsym(handle, c"lx_hook".as_ptr());
            let marker = libc::dlsym(handle, c"lx_runner_lifecycle_v2".as_ptr());
            libc::dlclose(handle);
            (entry, !hook.is_null(), !marker.is_null())
        };
        if entry != self.runner_run as *mut libc::c_void {
            return Err("lx_runner_run does not match the loaded lift image".into());
        }
        if hook && !versioned {
            return Err("rebuild the Mac lift image: lx_runner_lifecycle_v2 required".into());
        }
        Ok(versioned)
    }
}
