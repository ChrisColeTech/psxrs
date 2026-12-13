//! The macOS single-process run (docs/13 §3.3, Model 2; docs/waves/M5b.md): the player `dlopen`s
//! `lift-image.dylib` (`services::platform::LiftImage`), reserves the guest window at its base, and
//! runs the guest on this thread, serving every HLE import through one C→Rust callback over the
//! `os` registry. Guest memory, maps and thread calls go back into the image (`access`) — there is
//! no second process, so the Windows pipes, slots and write-watch mirror are gone.

use std::sync::{Arc, Mutex, PoisonError};

use os::{Backend, GuestCall, ImportTrace, RegistryError, Value};

use super::families::Devices;
use super::lift_protocol::faults;
use super::lift_protocol::trace::{self, Site};
use crate::lift::Manifest;
use crate::services::platform::{ImportCall, LiftImage};

#[path = "single_process/access.rs"]
mod access;

pub(super) use access::track_setup::progress_line;
#[path = "single_process/guest_call.rs"]
mod guest_call;
#[path = "single_process/import_args.rs"]
mod import_args;
#[path = "single_process/import_counts.rs"]
mod import_counts;

/// The shared state the import callback reads: the bound imports, the registry, guest memory and
/// the run's recorded stop. One run at a time in this process.
static RUN: Mutex<Option<Arc<Run>>> = Mutex::new(None);

struct Run {
    bound: Arc<super::lift_protocol::imports::Bound>,
    registry: Arc<os::Registry>,
    access: Arc<access::Access>,
    stop: Mutex<Option<String>>,
}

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
    let path = root.join(crate::constants::host::IMAGE);
    // Absolute, so the image finds its package beside itself whatever the working folder is.
    let path =
        std::path::absolute(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut image = LiftImage::open(&path)?;
    image.prepare().map_err(|code| {
        let step = format!("lx_guest_prepare step {code}");
        format!(
            "{}: the guest window could not be reserved ({step})",
            path.display()
        )
    })?;
    let track = access::track_setup::tracker(&image)?;
    let access = Arc::new(access::Access {
        image,
        protections: os::Protections::default(),
        closed: super::late_modules::closed(manifest),
        settle: std::sync::OnceLock::new(),
        generation: std::sync::atomic::AtomicU64::new(0),
        track,
    });
    let graphics = Arc::clone(&devices.graphics);
    let _ = access.settle.set(Box::new(move || graphics.settled()));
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
    let resolver = Arc::clone(&run.access);
    crate::services::platform::install_gfx(Some(Box::new(move |address, size, write| {
        resolver.resolve_gfx(address, size, write)
    })));
    crate::services::platform::install_hook(title_hooks(manifest, &run.access, devices));
    let code = image.run(serve, continuing);
    crate::services::platform::install_hook(None);
    crate::services::platform::install_gfx(None);
    *RUN.lock().map_err(|error| error.to_string())? = None;
    run.registry.stop_lifecycle();
    let stopped = run.stop.lock().map_err(|error| error.to_string())?.clone();
    let trace = run.registry.trace().map_err(|error| error.to_string())?;
    Ok(Done {
        stopped,
        trace,
        calls: run.registry.calls(),
        halted: code as u32,
    })
}

/// The title's hooks (`frames_ahead.rs`), over this run's guest memory, guest calls and GPU queue.
fn title_hooks(
    manifest: &Manifest,
    access: &Arc<access::Access>,
    devices: &Devices,
) -> Option<crate::services::platform::GuestHook> {
    let main = manifest.runtime_modules.iter().find(|module| module.main);
    let calls = Arc::clone(access);
    let graphics = Arc::clone(&devices.graphics);
    let guest = super::frames_ahead::Guest {
        memory: Arc::clone(access) as Arc<dyn os::GuestAccess>,
        call: Box::new(move |entry, arguments| calls.image.call_function(entry, &arguments)),
        settle: Box::new(move || graphics.settled()),
        stopped: Box::new(|| false),
    };
    let base = main.map_or(0, |module| module.selected_base);
    super::frames_ahead::install(&manifest.title_id, base, guest)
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

/// The run's import answer, from whichever guest thread called it: the value, or `None` to end
/// the run (a failed import halts the thread). The run's lock is not held while it is served, so
/// an import that waits for another guest thread's import does not stop that one.
fn serve(call: &ImportCall<'_>) -> Option<(u64, bool)> {
    let run = RUN.lock().unwrap_or_else(PoisonError::into_inner).clone()?;
    let (thread, caller) = (call.thread, call.caller);
    let answered = match run.bound.get(call.index as usize) {
        Ok(import) => {
            let (library, nid) = (import.module().to_owned(), import.nid().to_owned());
            import_counts::count(&library, &nid, thread);
            let args = import_args::ImportArgs {
                call,
                access: &run.access,
                import: (&library, &nid),
            };
            let bound = os::BoundCall {
                backend: Backend::Lift,
                thread,
                caller,
                args: &args,
            };
            let result = run.registry.call_bound(import, bound);
            if let Err(error) = &result
                && faults::is_fault(error)
            {
                let mut stop = run.stop.lock().unwrap_or_else(PoisonError::into_inner);
                // The first fault is the run's stop; what follows is that stop's consequence.
                if stop.is_none() {
                    let site = Site {
                        caller,
                        thread,
                        integers: *call.integers,
                        stack: [call.stack[0], call.stack[1]],
                    };
                    trace::write(&trace::fault_line(&library, &nid, &site, error));
                    *stop = Some(error.to_string());
                    drop(stop);
                    // Main may wait for the thread that failed: release every wait, as the
                    // Windows run does (its released waits are lifecycle stops, not faults).
                    run.registry.stop_lifecycle();
                }
            }
            result
        }
        Err(error) => Err(RegistryError::new("lift import", "index", error)),
    };
    match answered {
        Ok(Value::Integer(value)) => Some((value, true)),
        Ok(Value::Float(value)) => Some((value.to_bits(), false)),
        Err(_) => None,
    }
}
