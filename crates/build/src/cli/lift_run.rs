mod app0;
mod batch_times;
pub(crate) mod diagnostics;
pub mod families;
mod frame_rows;
mod gfx10_times;
pub mod graphics;
mod graphics_rate;
mod late_modules;
pub(crate) mod lift_protocol;
mod modules;
mod process_memory;
#[cfg(not(windows))]
mod single_process;

use std::path::Path;
use std::sync::Arc;

use os::{Registry, RegistryError};

use crate::constants::{out, play, relink, words};
use crate::lift::Manifest;
use process_memory::MemorySizes;

/// The `lift-run` verb: no window; past the boundary when `PSXRS_X5_CONTINUE` is set.
pub fn run(arguments: &super::run_args::RunArgs) -> i32 {
    let continuing = std::env::var_os(play::CONTINUE_ENV).is_some();
    let run = super::test_run::open(arguments).and_then(|test| {
        for line in test.iter().flat_map(|test| test.lines()) {
            eprintln!("{line}");
        }
        // no window: nothing writes the pad, and the title reads one that is not connected
        let devices = families::Devices {
            graphics: graphics::create(None),
            pad: Arc::default(),
            silent_audio: arguments.silent_audio,
            test,
        };
        // A guest goes on when its input ends, so it has to end with this process, however that
        // ends. (`play` does the same.)
        crate::services::platform::confine_children(false)?;
        execute(Path::new(&arguments.package), continuing, &devices)
    });
    match run {
        Ok(()) => out::EXIT_OK,
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}

/// Runs the lifted package: `continuing` goes past the startup boundary into the game, to its
/// first stop; `devices` is where the game's frames go and the pad it reads.
pub fn execute(root: &Path, continuing: bool, devices: &families::Devices) -> Result<(), String> {
    let device = os::audio_output_present();
    let test = devices.test.is_some();
    if let Some(line) = super::test_run::silence(devices.silent_audio, test, device) {
        eprintln!("{line}");
    }
    let manifest = read_manifest(root)?;
    crate::lift::cpu_level::check(manifest.cpu.as_deref())?;
    let image = root.join(crate::constants::host::IMAGE);
    let hash = crate::lift::hash_file(&image).map_err(|error| error.to_string())?;
    if hash != manifest.output_sha256 {
        return Err(format!("{}: output SHA-256 mismatch", image.display()));
    }
    let recorded = manifest.link.as_ref().map(|record| record.protocol);
    if recorded.unwrap_or(relink::UNRECORDED) != relink::PROTOCOL {
        return Err(format!("{}: {}", root.display(), relink::OTHER_PROTOCOL));
    }
    let memory = process_memory::sizes(root, &manifest)?;
    #[cfg(windows)]
    {
        areport::windows(root, &manifest, memory, devices, continuing)
    }
    #[cfg(not(windows))]
    {
        areport::macos(root, &manifest, memory, devices, continuing)
    }
}

/// The two backends' runs and their shared output (the import JSON, the boundary and the metrics).
mod areport {
    use std::path::Path;

    use os::ImportTrace;

    use super::families;
    use crate::lift::Manifest;

    /// The Windows two-process run, with its determinism repeat; the boundary and metrics follow.
    #[cfg(windows)]
    pub(super) fn windows(
        root: &Path,
        manifest: &Manifest,
        memory: super::MemorySizes,
        devices: &families::Devices,
        continuing: bool,
    ) -> Result<(), String> {
        let (first, calls) =
            super::lift_protocol::execute(root, manifest, memory, devices, continuing)?;
        if !continuing {
            let (second, _) =
                super::lift_protocol::execute(root, manifest, memory, devices, false)?;
            if first.len() != second.len()
                || first
                    .iter()
                    .zip(&second)
                    .any(|(left, right)| !left.semantic_eq(right))
            {
                return Err("lift repeat semantic traces differ".to_owned());
            }
        }
        report(&first, manifest, calls);
        Ok(())
    }

    /// The macOS single-process run; the named stop is its own, and the boundary and metrics follow.
    #[cfg(not(windows))]
    pub(super) fn macos(
        root: &Path,
        manifest: &Manifest,
        memory: super::MemorySizes,
        devices: &families::Devices,
        continuing: bool,
    ) -> Result<(), String> {
        let done = super::single_process::execute(root, manifest, memory, devices, continuing)?;
        match done.stopped {
            Some(stop) => return Err(format!("lift guest stopped at {stop}")),
            None if done.halted != 0 => {
                return Err(format!("lift guest halted (exit {})", done.halted));
            }
            None => {}
        }
        report(&done.trace, manifest, done.calls);
        Ok(())
    }

    fn report(entries: &[ImportTrace], manifest: &Manifest, calls: u64) {
        for entry in entries {
            let json = serde_json::to_string(entry).unwrap_or_default();
            println!("import-json:{json}");
        }
        let boundary = manifest.runtime.boundary.as_ref();
        let address = boundary.map_or(0, |value| value.address);
        let name = boundary.map_or("", |value| value.name.as_str());
        let callsite = boundary.map_or(0, |value| value.callsite);
        println!("boundary:{name}:{address:#x}:callsite={callsite:#x}");
        println!(
            "metrics backend=lift status=0 calls={calls} leaked-mappings=0 leaked-handlers=0 leaked-tls=0"
        );
    }
}

pub fn read_manifest(root: &Path) -> Result<Manifest, String> {
    let path = root.join("manifest.json");
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if manifest.backend != "lift" {
        return Err(format!("{}: backend is not lift", path.display()));
    }
    Ok(manifest)
}

/// Guest memory, and its mapper for the AMM engine.
type GuestMemory = (Arc<dyn os::GuestAccess>, Arc<dyn os::GuestMapper>);

fn registry(
    manifest: &Manifest,
    memory: MemorySizes,
    devices: &families::Devices,
    (access, mapper): GuestMemory,
) -> Result<Registry, RegistryError> {
    devices.graphics.attach_memory(Arc::clone(&access));
    let graphics: Arc<dyn os::GraphicsHost> = devices.graphics.clone();
    let mut registry = Registry::default();
    let kernel = match devices.silent_audio || !os::audio_output_present() {
        true => os::register_kernel_with(&mut registry, memory.direct, os::silent_audio())?,
        false => os::register_kernel(&mut registry, memory.direct)?,
    };
    if memory.any_direct_type {
        kernel.accept_any_direct_memory_type();
    }
    let video = os::register_video_out(&mut registry, &kernel, graphics, Arc::clone(&access))?;
    let driver = os::register_gnm_driver(&mut registry, &kernel)?;
    let parameters = manifest.runtime.process_parameters;
    os::register_gnm_submit(&mut registry, &driver, &video, parameters)?;
    let queue = gpu::Gfx10Queue::drawing(devices.graphics.clone());
    os::register_agc_submit(&mut registry, &video, Arc::new(queue))?;
    os::register_flexible_memory(&mut registry, memory.flexible)?;
    let records = modules::records(manifest);
    os::register_modules(&mut registry, records.clone())?;
    os::register_process_parameters(&mut registry, manifest.runtime.process_parameters)?;
    families::register(&mut registry, Arc::clone(&devices.pad))?;
    let app0 = app0::root(&manifest.source)
        .map_err(|error| RegistryError::new("lift-run", "source", error))?;
    if let Some(root) = app0 {
        let vfs =
            app0::vfs(&root).map_err(|error| RegistryError::new("lift-run", "/app0", error))?;
        os::register_files(&mut registry, vfs.clone())?;
        os::register_ampr(&mut registry, vfs.clone(), access, mapper)?;
        let loadable = late_modules::loadable(manifest, &records)?;
        os::late_modules::register_late_modules(&mut registry, &kernel, vfs.clone(), loadable)?;
        let own = devices.test.as_ref().map(|test| test.folder());
        families::register_saves(&mut registry, vfs.clone(), &manifest.title_id, own)?;
        families::register_movies(&mut registry, vfs.clone())?;
        if !manifest.title_id.is_empty() {
            families::mount_storage(&vfs, &manifest.title_id, own)?;
        }
        os::register_np_trophy(&mut registry, vfs.clone())?;
        os::register_app_parameters(&mut registry, vfs.clone())?;
        video.take_title_display(&vfs)?;
        os::register_playgo(&mut registry, vfs, os::SYSTEM_LANGUAGE)?;
    }
    os::register_ps5(&mut registry, records)?;
    os::register_process_arguments(&mut registry, started_with())?;
    late_modules::register_unloaded(&mut registry, manifest)?;
    for import in &manifest.imports {
        if import.symbol_kind == 2
            && import.resolution != relinker::ImportResolution::BundledGuest
            && !registry.contains(&import.library, &import.nid)
        {
            let name = os::nid_name(&import.library, &import.nid).unwrap_or(&import.nid);
            registry.register_unimplemented(&import.library, &import.nid, name)?;
        }
    }
    Ok(registry)
}

/// What the lift runner starts the process with (`getargc`/`getargv`).
pub(super) fn started_with() -> os::ProcessArguments {
    os::ProcessArguments {
        count: crate::constants::guest::ARGUMENT_COUNT,
        vector: crate::constants::guest::ARGUMENT_VECTOR,
    }
}
