use std::path::Path;

use os::{Args, Backend, Call, Registry};
use serde::Deserialize;

use crate::constants::{out, words};

#[derive(Deserialize)]
struct Manifest {
    backend: String,
    output_sha256: String,
    imports: Vec<Import>,
}

#[derive(Deserialize)]
struct Import {
    requester: String,
    slot: u64,
    nid: String,
    library: String,
}

struct StartupArgs;

impl Args for StartupArgs {
    fn integer(&self, _index: usize) -> Option<u64> {
        Some(0)
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        Some(0)
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        Some(0)
    }
}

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
    let manifest_path = root.join("manifest.json");
    let bytes = std::fs::read(&manifest_path)
        .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let manifest: Manifest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    if manifest.backend != "lift" {
        return Err(format!("{}: backend is not lift", manifest_path.display()));
    }
    let image = root.join("lift-image.exe");
    let hash = crate::lift::hash_file(&image).map_err(|error| error.to_string())?;
    if hash != manifest.output_sha256 {
        return Err(format!("{}: output SHA-256 mismatch", image.display()));
    }
    let import = manifest
        .imports
        .first()
        .ok_or_else(|| "lift package has no imports".to_owned())?;
    let registry = Registry::default();
    registry
        .call(Call {
            backend: Backend::Lift,
            thread: 1,
            module: &import.library,
            nid: &import.nid,
            caller: import.slot,
            args: &StartupArgs,
        })
        .map(|_| ())
        .map_err(|error| {
            format!(
                "headless startup stopped at {} slot {:#x}: {error}",
                import.requester, import.slot
            )
        })
}
