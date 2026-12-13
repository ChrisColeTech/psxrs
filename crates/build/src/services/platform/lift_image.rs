//! The macOS single-process run's image (docs/13 §3.3; docs/waves/M5b.md): `lift-image.dylib`
//! loaded with `dlopen` (a failure says `dlerror`'s reason), its `lx_*` symbols resolved once, and
//! safe calls into them (`calls`). The image's C (`lift::runner_macos_c`) is the other side of each
//! signature here. Imports come up through one callback (`serve`) to the run's `Serve`.

mod calls;
mod fault_pc;
mod serve;

use std::ffi::{CStr, CString, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use serve::LxHost;
pub(crate) use serve::{GuestHook, install_gfx, install_hook};
pub use serve::{ImportCall, Serve};

/// `LxGuestWindow`, which `lx_guest_prepare` fills.
#[repr(C)]
struct LxGuestWindow {
    base: *mut u8,
    size: u64,
    bound: u64,
}

/// The loaded image: its guest window (once prepared) and its entry points.
#[derive(Clone, Copy)]
pub struct LiftImage {
    /// The host address of guest address 0, and the end of the guest's span.
    pub base: usize,
    pub bound: u64,
    prepare: unsafe extern "C" fn(*mut LxGuestWindow) -> i32,
    runner_run: unsafe extern "C" fn(*const LxHost, i32) -> i32,
    request_stop: Option<unsafe extern "C" fn()>,
    read: unsafe extern "C" fn(u64, *mut u8, usize, *mut u64) -> i32,
    write: unsafe extern "C" fn(u64, *const u8, usize, *mut u64) -> i32,
    spawn: unsafe extern "C" fn(u64, u64, *const u64, u64, i32, *mut u64) -> u64,
    join: unsafe extern "C" fn(u64, *mut u64, *mut i32) -> i32,
    detach: unsafe extern "C" fn(u64) -> i32,
    set_exit_hook: unsafe extern "C" fn(u64),
    exit: unsafe extern "C" fn(),
    call_function: unsafe extern "C" fn(u64, *const u64, *mut u64) -> i32,
    map: unsafe extern "C" fn(u64, u64, u64) -> u64,
    reserve: unsafe extern "C" fn(u64, u64, u64, i32) -> u64,
    unmap: unsafe extern "C" fn(u64, u64) -> i32,
    protect: unsafe extern "C" fn(u64, u64, u32) -> i32,
    query: unsafe extern "C" fn(u64, u64) -> i32,
}

impl LiftImage {
    /// Loads the image with every undefined symbol bound now, and resolves its entry points.
    pub fn open(image: &Path) -> Result<Self, String> {
        let path = CString::new(image.as_os_str().as_bytes())
            .map_err(|error| format!("{}: {error}", image.display()))?;
        // SAFETY: a nul-terminated path; RTLD_NOW binds the image and its undefined symbols now,
        // so a missing one is this call's error, not a later crash.
        let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW) };
        if handle.is_null() {
            return Err(format!(
                "{}: could not be loaded: {}",
                image.display(),
                last_error()
            ));
        }
        let at = |error: String| format!("{}: {error}", image.display());
        // SAFETY: each name is the image's export of exactly the field's signature (the image's
        // C is `lift::runner_macos_c`); `handle` came from `dlopen` above and is never closed.
        unsafe {
            Ok(Self {
                base: 0,
                bound: 0,
                prepare: resolve(handle, c"lx_guest_prepare").map_err(at)?,
                runner_run: resolve(handle, c"lx_runner_run").map_err(at)?,
                request_stop: resolve(handle, c"lx_request_stop_v2").ok(),
                read: resolve(handle, c"lx_host_mem_read").map_err(at)?,
                write: resolve(handle, c"lx_host_mem_write").map_err(at)?,
                spawn: resolve(handle, c"lx_guest_spawn").map_err(at)?,
                join: resolve(handle, c"lx_guest_join").map_err(at)?,
                detach: resolve(handle, c"lx_guest_detach").map_err(at)?,
                set_exit_hook: resolve(handle, c"lx_guest_set_exit_hook").map_err(at)?,
                exit: resolve(handle, c"lx_guest_exit").map_err(at)?,
                call_function: resolve(handle, c"lx_guest_call_function").map_err(at)?,
                map: resolve(handle, c"lx_guest_map").map_err(at)?,
                reserve: resolve(handle, c"lx_guest_reserve").map_err(at)?,
                unmap: resolve(handle, c"lx_guest_unmap").map_err(at)?,
                protect: resolve(handle, c"lx_guest_protect").map_err(at)?,
                query: resolve(handle, c"lx_guest_query").map_err(at)?,
            })
        }
    }

    /// Optional addition to v2: no change to the host table or the guest CPU layout.
    pub(crate) fn stop_signal(self) -> Option<impl Fn() + Send + Sync + 'static> {
        let request = self.request_stop?;
        Some(move || {
            // SAFETY: this image stays loaded. Its zero-argument stop export only sets
            // an atomic flag, including before runner entry and during teardown.
            unsafe { request() }
        })
    }

    /// Reserves the guest window at its fixed base (`lx_guest_prepare`); its nonzero code is the
    /// step that failed.
    pub fn prepare(&mut self) -> Result<(), i32> {
        let mut window = LxGuestWindow {
            base: std::ptr::null_mut(),
            size: 0,
            bound: 0,
        };
        // SAFETY: `window` is a valid, writable `LxGuestWindow` for the call.
        let code = unsafe { (self.prepare)(&mut window) };
        if code != 0 {
            return Err(code);
        }
        let _ = window.size;
        self.base = window.base as usize;
        fault_pc::GUEST_BASE.store(self.base, std::sync::atomic::Ordering::SeqCst);
        self.bound = window.bound;
        Ok(())
    }

    /// Runs the guest on this thread (`lx_runner_run`), answering its imports with `serve`, and
    /// returns its exit code; `continuing` goes past the startup boundary into the game.
    pub fn run(&self, serve: Serve, continuing: bool) -> i32 {
        let host = serve::install(Some(serve));
        // SAFETY: `host` outlives the call; the image calls `host_import` only during it.
        let code = unsafe { (self.runner_run)(&host, i32::from(continuing)) };
        let _ = serve::install(None);
        code
    }
}

/// The calling thread's last `dlopen`/`dlsym` failure.
fn last_error() -> String {
    // SAFETY: `dlerror` returns null or this thread's nul-terminated message, which stays valid
    // until this thread's next `dl*` call; it is copied out at once.
    let text = unsafe { libc::dlerror() };
    if text.is_null() {
        return "dlerror gave no reason".to_owned();
    }
    // SAFETY: non-null, nul-terminated, valid until the next `dl*` call on this thread.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

/// Resolves one export to a function pointer of the caller's type.
///
/// # Safety
///
/// `handle` must come from `dlopen`, and `T` must be the export's exact function-pointer type.
unsafe fn resolve<T>(handle: *mut c_void, name: &CStr) -> Result<T, String> {
    // SAFETY: the caller guarantees `handle`; `name` is nul-terminated.
    let symbol = unsafe { libc::dlsym(handle, name.as_ptr()) };
    if symbol.is_null() {
        let name = name.to_string_lossy();
        return Err(format!("does not export {name}: {}", last_error()));
    }
    // SAFETY: the caller guarantees `T` is a function pointer, the size of `symbol`.
    Ok(unsafe { std::mem::transmute_copy(&symbol) })
}
