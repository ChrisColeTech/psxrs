//! The loaded-module table the HLE reports (`sceKernelGetModuleInfoFromAddr`), from the lift
//! manifest's mapped modules. A `.prx` is named `<name>.sprx` as the kernel reports it
//! (shadPS4Plus `src/core/module.cpp:377-380`); the main executable keeps its file name.

use crate::lift::Manifest;

/// Each call makes new gates, so one list serves a whole run.
pub fn records(manifest: &Manifest) -> Vec<os::ModuleRecord> {
    manifest
        .runtime_modules
        .iter()
        .map(|module| {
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
                    .map(|segment| (segment.address, segment.size, segment.flags))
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
                gate: match module.late {
                    Some(_) => os::late_modules::LoadGate::closed(),
                    None => os::late_modules::LoadGate::default(),
                },
            }
        })
        .collect()
}
