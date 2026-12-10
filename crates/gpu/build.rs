//! The translator version of the module store (`services/module_store.rs`): a SHA-256 over
//! everything that decides what a kept translation holds. That is the whole `shader` crate
//! (its sources, data tables, build script and manifest), the workspace lock file (the SPIR-V
//! emitter's version), and the `gpu` files that turn a compile into a kept record. Any change
//! to one of them is a new version, so a translation kept by another build is never used.

use std::error::Error;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Relative to this crate. Folders are read whole.
const INPUTS: [&str; 13] = [
    "../shader/src",
    "../shader/data",
    "../shader/build.rs",
    "../shader/Cargo.toml",
    "../../Cargo.lock",
    "build.rs",
    "src/model/words.rs",
    "src/formats/module_codec.rs",
    "src/formats/resource_codec.rs",
    "src/formats/resource_parts.rs",
    "src/formats/resource_built.rs",
    "src/services/renderer/modules_compile.rs",
    "src/services/renderer/compute_wave_store.rs",
];

/// Every file under `path`, or `path` itself, in a fixed order.
fn files(path: &Path, found: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    if !path.is_dir() {
        found.push(path.to_path_buf());
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(path)?
        .map(|entry| entry.map(|it| it.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for entry in entries {
        files(&entry, found)?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut hasher = Sha256::new();
    for input in INPUTS {
        println!("cargo:rerun-if-changed={input}");
        let mut found = Vec::new();
        files(Path::new(input), &mut found)?;
        for file in found {
            let bytes = std::fs::read(&file).map_err(|error| format!("{file:?}: {error}"))?;
            let name = file.to_string_lossy().replace('\\', "/");
            hasher.update((name.len() as u64).to_le_bytes());
            hasher.update(name.as_bytes());
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(&bytes);
        }
    }
    let digest = hasher.finalize();
    let words: Vec<String> = digest.iter().map(|byte| format!("{byte:#04x}")).collect();
    let text = format!(
        "/// SHA-256 of the translator's sources (`build.rs`).\n\
         pub const TRANSLATOR_VERSION: [u8; 32] = [{}];\n",
        words.join(", ")
    );
    let out = PathBuf::from(std::env::var("OUT_DIR")?).join("translator_version.rs");
    std::fs::write(out, text)?;
    Ok(())
}
