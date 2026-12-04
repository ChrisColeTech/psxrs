//! The modules a title loads while it runs: `sceKernelLoadStartModule`,
//! `sceKernelStopUnloadModule` and `sceKernelDlsym` over modules the build linked.
//!
//! A module's code and data are in the image from the start, at fixed addresses. Until the load,
//! the function slots that import from it stop the run by name when called, the data slots point
//! where nothing is ever mapped, its start routine has not run, and no module query reports it.
//!
//! A handle is the module's place in the build's list, with the main program at 0 (shadPS4Plus
//! numbers loaded modules the same way, `core/linker.cpp:153-173`). A module started with the
//! program holds one reference (rps5e `ps5hle/modules.rs:273-281`).
//!
//! The title's code is called with no lock held, on a thread made for the call: it has its own
//! thread id, TLS, `errno` and a stack of 1 MiB. The console calls it on the caller's thread.

mod gate;
mod load;
mod nid;
mod stop;
mod symbols;

use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::startup_sync::State;
use crate::{Args, GuestCall, KernelServices, Registry, RegistryError, Value, Vfs};

pub use gate::LoadGate;

const LIBRARY: &str = "libkernel";
const LOAD: &str = "sceKernelLoadStartModule";
const STOP: &str = "sceKernelStopUnloadModule";
const DLSYM: &str = "sceKernelDlsym";
const NO_ENTRY: u64 = 0x8002_0002;
const NO_SUCH: u64 = 0x8002_0003;
const MAIN_THREAD: u64 = 1;

/// One module of the build.
#[derive(Clone, Debug, Default)]
pub struct LoadableModule {
    /// Its path in the title's files, without `/app0/`.
    pub path: String,
    pub main: bool,
    /// The title loads it; otherwise it is started with the program.
    pub late: bool,
    /// Why it cannot be loaded, if it cannot.
    pub refused: Option<String>,
    /// `DT_INIT` and `DT_FINI`.
    pub start: Option<u64>,
    pub stop: Option<u64>,
    /// Each exported symbol's NID and address.
    pub exports: Vec<(String, u64)>,
    /// Each slot that imports from it, and what the slot holds once it is loaded.
    pub slots: Vec<(u64, u64)>,
    /// What the module queries ask; open while it is loaded.
    pub gate: LoadGate,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Phase {
    Unloaded,
    Starting,
    /// How many loads are not undone.
    Loaded(u64),
    Stopping,
    /// Unloaded again. Its data is not as it was at first, so it is not loaded twice.
    Gone,
    /// Its start did not come back.
    Failed,
}

/// A module's slots, and what each held before the module was loaded.
type Held = Vec<(u64, [u8; 8])>;

struct Modules {
    list: Vec<LoadableModule>,
    phases: Mutex<Vec<Phase>>,
    /// What the slots of each loaded module held before it.
    unbound: Mutex<Vec<Held>>,
    changed: Condvar,
    sync: State,
    threads: CreatedThreads,
    vfs: Vfs,
}

/// The threads the title made with `scePthreadCreate`. Thread ids are never used twice.
#[derive(Clone, Default)]
pub(crate) struct CreatedThreads(Arc<Mutex<BTreeSet<u64>>>);

impl CreatedThreads {
    pub(crate) fn add(&self, thread: u64) -> Result<(), RegistryError> {
        let mut threads = self.0.lock().map_err(|_| poisoned("created threads"))?;
        threads.insert(thread);
        Ok(())
    }

    /// The thread has been joined or has exited: the backend may give its id to another thread,
    /// which may be one made to call a function.
    pub(crate) fn remove(&self, thread: u64) -> Result<(), RegistryError> {
        let mut threads = self.0.lock().map_err(|_| poisoned("created threads"))?;
        threads.remove(&thread);
        Ok(())
    }

    /// Whether this is main or a thread the title made, so not one made to call a function.
    fn holds(&self, thread: u64) -> Result<bool, RegistryError> {
        let threads = self.0.lock().map_err(|_| poisoned("created threads"))?;
        Ok(thread == MAIN_THREAD || threads.contains(&thread))
    }
}

/// Registers the calls over the build's modules, in the order of its list.
pub fn register_late_modules(
    registry: &mut Registry,
    kernel: &KernelServices,
    vfs: Vfs,
    list: Vec<LoadableModule>,
) -> Result<(), RegistryError> {
    let phase = |module: &LoadableModule| match module.late {
        true => Phase::Unloaded,
        false => Phase::Loaded(1),
    };
    let modules = Arc::new(Modules {
        phases: Mutex::new(list.iter().map(phase).collect()),
        unbound: Mutex::new(vec![Vec::new(); list.len()]),
        list,
        changed: Condvar::new(),
        sync: Arc::clone(&kernel.sync),
        threads: kernel.threads.clone(),
        vfs,
    });
    type Function = fn(&dyn Args, &Modules) -> Result<u64, RegistryError>;
    let calls: [(&str, &str, usize, Function); 3] = [
        ("wzvqT4UqKX8", LOAD, 6, load::load),
        ("QKd0qM58Qes", STOP, 6, stop::stop),
        ("LwG8g3niqwA", DLSYM, 3, symbols::find),
    ];
    for (nid, name, arity, function) in calls {
        let modules = Arc::clone(&modules);
        let call = move |args: &dyn Args| function(args, &modules).map(Value::Integer);
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(call))?;
    }
    Ok(())
}

impl Modules {
    fn phases(&self) -> Result<MutexGuard<'_, Vec<Phase>>, RegistryError> {
        self.phases.lock().map_err(|_| poisoned("modules"))
    }

    fn set(&self, index: usize, phase: Phase) -> Result<(), RegistryError> {
        self.phases()?[index] = phase;
        self.changed.notify_all();
        Ok(())
    }
}

/// Calls a module's start or stop routine with `(args, argp, 0)`. It calls a third argument that
/// is not 0, in place of the module's own routine.
fn run(args: &dyn Args, entry: u64, size: u64, pointer: u64) -> Result<u32, RegistryError> {
    let arguments = [size, pointer, 0, 0];
    let result = args.guest_call(GuestCall::Function { entry, arguments })?;
    Ok(result.value as u32)
}

/// A case the references do not settle, or that is not supported.
fn unsettled(call: &'static str, case: impl Into<String>) -> RegistryError {
    RegistryError::new("Unimplemented", format!("{LIBRARY}:{call}"), case)
}

fn poisoned(what: &'static str) -> RegistryError {
    RegistryError::new("late modules", what, "lock poisoned")
}
