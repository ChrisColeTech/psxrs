//! The macOS single-process run (docs/13 §3.3, Model 2; docs/waves/M5b.md): the player `dlopen`s
//! `lift-image.dylib` and calls its `lx_guest_prepare` (reserve the guest window at its base) then
//! `lx_runner_run`, serving every HLE import through one C→Rust callback over the `os` registry.
//! Guest memory, maps and thread calls go back into the dylib through its `lx_guest_*` symbols —
//! there is no second process, so the Windows pipes, slots and write-watch mirror are gone.

use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use os::{Backend, GuestCall, ImportTrace, RegistryError, Value};

use super::families::Devices;
use super::lift_protocol::faults;
use super::lift_protocol::trace::{self, Site};
use crate::lift::Manifest;

#[path = "single_process/access.rs"]
pub(super) mod access;

/// The dylib's guest operations, resolved once at load and called by `access::Access`.
#[derive(Clone, Copy)]
pub(super) struct GuestOps {
    pub(super) base: usize,
    pub(super) bound: u64,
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

struct LxHost {
    // Written here, read by the dylib through the pointer; Rust never reads it back.
    #[allow(dead_code)]
    host_import: unsafe extern "C" fn(
        u32,
        u64,
        u64,
        *const u64,
        *const u64,
        *const u64,
        u64,
        *mut u64,
        *mut i32,
    ) -> i32,
}

#[repr(C)]
struct LxGuestWindow {
    base: *mut u8,
    // Filled by `lx_guest_prepare`, read from C; the Rust side uses only `base` and `bound`.
    #[allow(dead_code)]
    size: u64,
    bound: u64,
}

/// The shared state the import callback reads: the bound imports, the registry, guest memory and
/// the run's recorded stop. One run at a time in this process.
static RUN: Mutex<Option<Arc<Run>>> = Mutex::new(None);

struct Run {
    bound: Arc<super::lift_protocol::imports::Bound>,
    registry: Arc<Registry>,
    access: Arc<access::Access>,
    stop: Mutex<Option<String>>,
}

type Registry = os::Registry;

/// The named stop: a failed import's message, or the guest's halt.
pub(super) struct Done {
    pub(super) stopped: Option<String>,
    pub(super) trace: Vec<ImportTrace>,
    pub(super) calls: u64,
    pub(super) halted: u32,
}

pub(super) fn execute(
    root: &std::path::Path,
    manifest: &Manifest,
    memory: super::MemorySizes,
    devices: &Devices,
    continuing: bool,
) -> Result<Done, String> {
    let image = std::path::Path::new(root).join(crate::constants::host::IMAGE);
    let handle = dlopen(&image)?;
    let ops = resolve_ops(handle)?;
    let mut window = LxGuestWindow {
        base: std::ptr::null_mut(),
        size: 0,
        bound: 0,
    };
    // SAFETY: `lx_guest_prepare` fills `window` with the reserved base, size and span.
    if unsafe { prepare(handle, &mut window) } != 0 {
        return Err(format!(
            "{}: the guest window could not be reserved",
            image.display()
        ));
    }
    let ops = GuestOps {
        base: window.base as usize,
        bound: window.bound,
        ..ops
    };
    let closed = super::late_modules::closed(manifest);
    let access = Arc::new(access::Access {
        ops,
        protections: os::Protections::default(),
        closed,
        settle: std::sync::OnceLock::new(),
    });
    let graphics = Arc::clone(&devices.graphics);
    let settle = Box::new(move || graphics.settled());
    let _ = access.settle.set(settle);
    let gpu: super::GuestMemory = (access.clone(), access.clone());
    let registry = Arc::new(
        super::registry(manifest, memory, devices, gpu).map_err(|error| error.to_string())?,
    );
    devices.graphics.stop_registry_on_close(&registry);
    if continuing {
        registry.forget_calls().map_err(|error| error.to_string())?;
    }
    let hosts = super::lift_protocol::imports::host_imports(manifest);
    let bound = Arc::new(super::lift_protocol::imports::Bound::new(&registry, &hosts));
    let run = Arc::new(Run {
        bound,
        registry,
        access,
        stop: Mutex::new(None),
    });
    *RUN.lock().map_err(|error| error.to_string())? = Some(Arc::clone(&run));
    let host = LxHost { host_import: serve };
    // SAFETY: `run` is installed above; `lx_runner_run` runs the guest and returns its exit code.
    let code = unsafe { runner_run(handle, &host) };
    *RUN.lock().map_err(|error| error.to_string())? = None;
    run.registry.stop_lifecycle();
    let stopped = run.stop.lock().map_err(|error| error.to_string())?.clone();
    let trace = run.registry.trace().map_err(|error| error.to_string())?;
    let result = Done {
        stopped,
        trace,
        calls: run.registry.calls(),
        halted: code as u32,
    };
    Ok(result)
}

pub(super) fn refuse_closed(
    closed: &std::ops::Range<u64>,
    address: u64,
    size: u64,
) -> Result<(), RegistryError> {
    super::lift_protocol::closed::check(closed, address, size)
}

pub(super) fn refuse_call(
    closed: &std::ops::Range<u64>,
    call: &GuestCall,
) -> Result<(), RegistryError> {
    super::lift_protocol::closed::check_call(closed, call)
}

/// The run's import answer, from whichever guest thread called it. Returns 0 to continue the
/// guest, 1 to end the run (a failed import halts the thread).
unsafe extern "C" fn serve(
    index: u32,
    thread: u64,
    caller: u64,
    integers: *const u64,
    vectors: *const u64,
    stack: *const u64,
    fs_base: u64,
    value: *mut u64,
    integer: *mut i32,
) -> i32 {
    // SAFETY: the callback only runs with `RUN` installed for this thread's call.
    let run = RUN.lock().unwrap_or_else(|lock| lock.into_inner());
    let Some(run) = run.clone() else {
        return 1;
    };
    // SAFETY: the runner keeps these arrays alive for the call; their lengths are the ABI's.
    let integers = unsafe { std::slice::from_raw_parts(integers, 6) };
    // SAFETY: as above, the runner owns 16 vector words for the whole call.
    let vectors = unsafe { std::slice::from_raw_parts(vectors, 16) };
    // SAFETY: as above, the runner owns 4 stack words for the whole call.
    let stack = unsafe { std::slice::from_raw_parts(stack, 4) };
    let args = access::ImportArgs {
        integers,
        vectors,
        stack,
        fs_base,
        thread,
        access: &run.access,
    };
    let answered = match run.bound.get(index as usize) {
        Ok(import) => {
            let call = os::BoundCall {
                backend: Backend::Lift,
                thread,
                caller,
                args: &args,
            };
            let (library, nid) = (import.module().to_owned(), import.nid().to_owned());
            let result = run.registry.call_bound(import, call);
            if let Err(error) = &result
                && faults::is_fault(error)
            {
                let site = Site {
                    caller,
                    thread,
                    integers: integers.try_into().unwrap_or_default(),
                    stack: [
                        stack.first().copied().unwrap_or(0),
                        stack.get(1).copied().unwrap_or(0),
                    ],
                };
                trace::write(&trace::fault_line(&library, &nid, &site, error));
                let mut stop = run.stop.lock().unwrap_or_else(|lock| lock.into_inner());
                if stop.is_none() {
                    *stop = Some(error.to_string());
                }
            }
            result
        }
        Err(error) => Err(RegistryError::new("lift import", "index", error)),
    };
    match answered {
        Ok(Value::Integer(v)) => {
            // SAFETY: the runner passes both out-pointers for this one call and owns their writes.
            unsafe {
                *value = v;
                *integer = 1
            };
            0
        }
        Ok(Value::Float(v)) => {
            // SAFETY: the runner passes both out-pointers for this one call and owns their writes.
            unsafe {
                *value = v.to_bits();
                *integer = 0
            };
            0
        }
        Err(_) => {
            // SAFETY: the runner passes both out-pointers for this one call and owns their writes.
            unsafe {
                *value = 0;
                *integer = 1
            };
            1
        }
    }
}

fn dlopen(image: &std::path::Path) -> Result<*mut c_void, String> {
    let path = std::ffi::CString::new(image.display().to_string())
        .map_err(|error| format!("{}: {error}", image.display()))?;
    // SAFETY: an absolute dylib path; RTLD_NOW binds it and its undefined symbols now.
    let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW) };
    if handle.is_null() {
        return Err(format!("{}: could not be loaded", image.display()));
    }
    Ok(handle)
}

fn resolve_ops(handle: *mut c_void) -> Result<GuestOps, String> {
    // SAFETY: `resolve` only transmutes a resolved symbol pointer of matching size.
    unsafe {
        Ok(GuestOps {
            base: 0,
            bound: 0,
            read: resolve(handle, b"lx_host_mem_read\0")?,
            write: resolve(handle, b"lx_host_mem_write\0")?,
            spawn: resolve(handle, b"lx_guest_spawn\0")?,
            join: resolve(handle, b"lx_guest_join\0")?,
            detach: resolve(handle, b"lx_guest_detach\0")?,
            set_exit_hook: resolve(handle, b"lx_guest_set_exit_hook\0")?,
            exit: resolve(handle, b"lx_guest_exit\0")?,
            call_function: resolve(handle, b"lx_guest_call_function\0")?,
            map: resolve(handle, b"lx_guest_map\0")?,
            reserve: resolve(handle, b"lx_guest_reserve\0")?,
            unmap: resolve(handle, b"lx_guest_unmap\0")?,
            protect: resolve(handle, b"lx_guest_protect\0")?,
            query: resolve(handle, b"lx_guest_query\0")?,
        })
    }
}

/// Resolves one exported symbol to a function pointer of the caller's type.
unsafe fn resolve<T>(handle: *mut c_void, name: &'static [u8]) -> Result<T, String> {
    // SAFETY: the caller guarantees `handle` came from `dlopen` and `name` is nul-terminated.
    let symbol = unsafe { libc::dlsym(handle, name.as_ptr().cast()) };
    if symbol.is_null() {
        return Err(format!(
            "the image does not export {}",
            String::from_utf8_lossy(name)
        ));
    }
    // SAFETY: the caller knows the symbol's ABI; `transmute_copy` matches pointer sizes.
    Ok(unsafe { std::mem::transmute_copy(&symbol) })
}

/// Calls the image's `lx_guest_prepare`, which fills `window` with the guest mapping.
///
/// # Safety
///
/// `handle` must come from `dlopen` and export `lx_guest_prepare` with this signature;
/// `window` must point at a writable `LxGuestWindow`.
unsafe fn prepare(handle: *mut c_void, window: *mut LxGuestWindow) -> i32 {
    // SAFETY: the caller guarantees `handle` came from `dlopen`; the name is nul-terminated.
    let symbol = unsafe { libc::dlsym(handle, c"lx_guest_prepare".as_ptr().cast()) };
    let call: unsafe extern "C" fn(*mut LxGuestWindow) -> i32 =
        // SAFETY: the caller guarantees the symbol has this signature.
        unsafe { std::mem::transmute_copy(&symbol) };
    // SAFETY: the caller guarantees `window` is a valid, writable `LxGuestWindow`.
    unsafe { call(window) }
}

/// Calls the image's `lx_runner_run`, which runs the guest with `host` for imports.
///
/// # Safety
///
/// `handle` must come from `dlopen` and export `lx_runner_run` with this signature;
/// `host` must remain valid for the whole call.
unsafe fn runner_run(handle: *mut c_void, host: *const LxHost) -> i32 {
    // SAFETY: the caller guarantees `handle` came from `dlopen`; the name is nul-terminated.
    let symbol = unsafe { libc::dlsym(handle, c"lx_runner_run".as_ptr().cast()) };
    let call: unsafe extern "C" fn(*const LxHost) -> i32 =
        // SAFETY: the caller guarantees the symbol has this signature.
        unsafe { std::mem::transmute_copy(&symbol) };
    // SAFETY: the caller guarantees `host` stays valid for the whole call.
    unsafe { call(host) }
}
