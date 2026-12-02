//! Native startup feeds the same module/process/memory HLE models as the lift runner.
//! Module names and fields: startup_modules.rs documents the shadPS4 reference facts.
//! Memory budgets: package_startup uses the existing X4 process-parameter interpretation.

use crate::{LoadedPackage, Registry, RuntimeError};

impl LoadedPackage {
    /// Register per-process state before any initializer can query it.
    pub fn register_process(&self, registry: &mut Registry) -> Result<(), RuntimeError> {
        let (_, flexible) = crate::package_startup::memory_sizes(self)?;
        let modules = self.manifest.modules.iter().map(record).collect();
        os::register_modules(registry, modules)
            .and_then(|()| {
                os::register_process_parameters(registry, self.manifest.runtime.process_parameters)
            })
            .and_then(|()| os::register_flexible_memory(registry, flexible))
            .map_err(|error| RuntimeError::new("native process", "registration", error.to_string()))
    }
}

fn record(module: &relinker::ModuleManifest) -> os::ModuleRecord {
    let file = module
        .path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&module.path);
    let name = file
        .strip_suffix(".prx")
        .map_or_else(|| file.to_owned(), |stem| format!("{stem}.sprx"));
    os::ModuleRecord {
        name,
        segments: module
            .segments
            .iter()
            .map(|s| (s.address, s.size, s.flags))
            .collect(),
        tls: module.tls.as_ref().map(|tls| {
            (
                tls.module_id as u32,
                tls.image,
                tls.file_size as u32,
                tls.memory_size as u32,
                tls.offset_from_tcb.unsigned_abs() as u32,
                tls.alignment as u32,
            )
        }),
        init: module.initializer.unwrap_or(0),
        fini: module.finalizer.unwrap_or(0),
        eh_frame: module.eh_frame.map(|eh| {
            (
                eh.header_address,
                eh.header_size as u32,
                eh.frame_address,
                eh.frame_size as u32,
            )
        }),
        gate: os::late_modules::LoadGate::default(),
    }
}
