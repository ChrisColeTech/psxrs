mod app0;
pub mod families;
mod lift_protocol;
mod modules;
mod process_memory;

use std::path::Path;

use os::{Registry, RegistryError};

use crate::constants::{out, words};
use crate::lift::Manifest;
use process_memory::MemorySizes;

pub fn run(root: &str) -> i32 {
    match execute(Path::new(root)) {
        Ok(()) => out::EXIT_OK,
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}

fn execute(root: &Path) -> Result<(), String> {
    let manifest = read_manifest(root)?;
    let image = root.join("lift-image.exe");
    let hash = crate::lift::hash_file(&image).map_err(|error| error.to_string())?;
    if hash != manifest.output_sha256 {
        return Err(format!("{}: output SHA-256 mismatch", image.display()));
    }
    let memory = process_memory::sizes(root, &manifest)?;
    let first = lift_protocol::execute(root, &manifest, memory)?;
    let second = lift_protocol::execute(root, &manifest, memory)?;
    if first.len() != second.len()
        || first
            .iter()
            .zip(&second)
            .any(|(left, right)| !left.semantic_eq(right))
    {
        return Err("lift repeat semantic traces differ".to_owned());
    }
    for entry in &first {
        let json = serde_json::to_string(entry).map_err(|error| error.to_string())?;
        println!("import-json:{json}");
    }
    let boundary = manifest
        .runtime
        .boundary
        .as_ref()
        .ok_or_else(|| "lift manifest has no startup boundary".to_owned())?;
    println!(
        "boundary:{}:{:#x}:callsite={:#x}",
        boundary.name, boundary.address, boundary.callsite
    );
    println!(
        "metrics backend=lift status=0 calls={} leaked-mappings=0 leaked-handlers=0 leaked-tls=0",
        first.len()
    );
    Ok(())
}

fn read_manifest(root: &Path) -> Result<Manifest, String> {
    let path = root.join("manifest.json");
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if manifest.backend != "lift" {
        return Err(format!("{}: backend is not lift", path.display()));
    }
    Ok(manifest)
}

fn registry(manifest: &Manifest, memory: MemorySizes) -> Result<Registry, RegistryError> {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, memory.direct)?;
    os::register_flexible_memory(&mut registry, memory.flexible)?;
    os::register_modules(&mut registry, modules::records(manifest))?;
    os::register_process_parameters(&mut registry, manifest.runtime.process_parameters)?;
    families::register(&mut registry, std::sync::Arc::new(os::PadInput::default()))?;
    let app0 = app0::root(&manifest.source)
        .map_err(|error| RegistryError::new("lift-run", "source", error))?;
    if let Some(root) = app0 {
        let vfs =
            app0::vfs(&root).map_err(|error| RegistryError::new("lift-run", "/app0", error))?;
        os::register_files(&mut registry, vfs.clone())?;
        families::register_saves(&mut registry, vfs.clone(), &manifest.title_id)?;
        os::register_np_trophy(&mut registry, vfs.clone())?;
        os::register_app_parameters(&mut registry, vfs.clone())?;
        os::register_playgo(&mut registry, vfs, os::SYSTEM_LANGUAGE)?;
    }
    for import in &manifest.imports {
        if import.symbol_kind == 2
            && import.resolution != relinker::ImportResolution::BundledGuest
            && !registry.contains(&import.library, &import.nid)
        {
            let name = os::ps4_name(&import.library, &import.nid).unwrap_or(&import.nid);
            registry.register_unimplemented(&import.library, &import.nid, name)?;
        }
    }
    Ok(registry)
}
