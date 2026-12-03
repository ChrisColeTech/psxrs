use crate::runtime_validation::validate_hooks;
use crate::{EntryTable, LoadedPackage, RawDispatcher, RuntimeError};

#[derive(Clone, Debug)]
pub struct SyntheticHooks {
    pub initializers: Vec<u64>,
    pub finalizers: Vec<u64>,
    pub tls_callbacks: Vec<u64>,
    pub main: u64,
    pub thread_entry: u64,
    pub callback: u64,
    pub red_zone_leaf: u64,
    pub thread_count: usize,
    pub stack_size: usize,
    pub host_library: String,
    pub host_nid: String,
    pub raw_trap: String,
    pub raw_number: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RunMetrics {
    pub backend: &'static str,
    pub mappings: usize,
    pub threads_started: usize,
    pub callbacks: usize,
    pub faults: usize,
    pub leaked_mappings: usize,
    pub leaked_handlers: usize,
    pub leaked_tls_slots: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunReport {
    pub exit_status: u64,
    pub trace: Vec<String>,
    pub metrics: RunMetrics,
}

#[derive(Clone)]
pub struct NativeRuntime {
    pub(crate) package: LoadedPackage,
    entries: EntryTable,
    pub(crate) raw: RawDispatcher,
    pub(crate) registry: os::Registry,
    vfs: Option<os::Vfs>,
    pub(crate) startup_boundary: bool,
    pub(crate) graphics: Option<crate::graphics::GraphicsSetup>,
}

impl NativeRuntime {
    pub fn new(package: LoadedPackage) -> Result<Self, RuntimeError> {
        let entries = package.entries()?;
        Ok(Self {
            package,
            entries,
            raw: RawDispatcher::default(),
            registry: os::Registry::default(),
            vfs: None,
            startup_boundary: true,
            graphics: None,
        })
    }

    pub fn entries_mut(&mut self) -> &mut EntryTable {
        &mut self.entries
    }

    pub fn raw_mut(&mut self) -> &mut RawDispatcher {
        &mut self.raw
    }

    pub fn registry_mut(&mut self) -> &mut os::Registry {
        &mut self.registry
    }

    pub fn set_vfs(&mut self, vfs: os::Vfs) {
        self.vfs = Some(vfs);
    }

    pub fn continue_past_startup(&mut self) {
        self.startup_boundary = false;
    }

    /// Register shared graphics on the kernel already installed in this runtime's registry.
    /// The factory runs only after fixed module mappings have succeeded.
    pub fn set_graphics(&mut self, kernel: os::KernelServices, factory: crate::GraphicsFactory) {
        self.graphics = Some(crate::graphics::GraphicsSetup { kernel, factory });
    }

    pub fn run(&self, hooks: &SyntheticHooks) -> Result<RunReport, RuntimeError> {
        validate_hooks(&self.package, hooks)?;
        self.run_platform(hooks)
    }

    pub fn run_real(&self) -> Result<RunReport, RuntimeError> {
        crate::runtime_real::run(self)
    }

    #[cfg(windows)]
    fn run_platform(&self, hooks: &SyntheticHooks) -> Result<RunReport, RuntimeError> {
        use crate::services::platform::execution::{Session, counters};

        let (before_mappings, before_handlers, before_tls, before_faults) = counters();
        let (mut trace, exit_status, callbacks) = {
            let session = Session::new(&self.package, &self.raw, &self.registry, None, true)?;
            let mut trace = vec!["backend:native".to_owned()];
            for address in &hooks.initializers {
                session.call(*address)?;
                trace.push(format!("init:{address:#x}"));
            }
            for address in &hooks.tls_callbacks {
                session.call(*address)?;
                trace.push(format!("tls:process-attach:{address:#x}"));
            }
            trace.push("main:enter".to_owned());
            let exit_status = session.call(hooks.main)?;
            let results = crate::runtime_threads::run_guest_threads(
                &self.package,
                &self.entries,
                hooks,
                session.tls_slot(),
            )?;
            for result in results {
                trace.extend(result.trace);
            }
            trace.push(format!("main:return:{exit_status}"));
            for address in hooks.tls_callbacks.iter().rev() {
                session.call(*address)?;
                trace.push(format!("tls:process-detach:{address:#x}"));
            }
            for address in hooks.finalizers.iter().rev() {
                session.call(*address)?;
                trace.push(format!("fini:{address:#x}"));
            }
            (
                trace,
                exit_status,
                hooks.tls_callbacks.len() * 2
                    + hooks.thread_count * (hooks.tls_callbacks.len() * 2 + 1),
            )
        };
        let (after_mappings, after_handlers, after_tls, after_faults) = counters();
        trace.push("cleanup:complete".to_owned());
        Ok(RunReport {
            exit_status,
            trace,
            metrics: RunMetrics {
                backend: "native",
                mappings: self.package.modules.len(),
                threads_started: hooks.thread_count,
                callbacks,
                faults: after_faults.saturating_sub(before_faults),
                leaked_mappings: after_mappings.saturating_sub(before_mappings),
                leaked_handlers: after_handlers.saturating_sub(before_handlers),
                leaked_tls_slots: after_tls.saturating_sub(before_tls),
            },
        })
    }

    #[cfg(not(windows))]
    fn run_platform(&self, _hooks: &SyntheticHooks) -> Result<RunReport, RuntimeError> {
        Err(RuntimeError::new(
            "native execution",
            std::env::consts::OS,
            "unsupported host platform",
        ))
    }
}
