use sha2::{Digest, Sha256};

use crate::{NativePackage, OutputFile, RelinkError, RelinkInput};

/// Builds a synthetic conversion package whose PE executes every native-link boundary.
pub fn build_trace_fixture(input: &RelinkInput) -> Result<NativePackage, RelinkError> {
    let mut package = crate::package_image::build(input)?;
    let has_tls = package
        .manifest
        .patches
        .iter()
        .any(|patch| patch.class == "fs-memory" && patch.action.starts_with("static-"));
    let has_nid = package
        .manifest
        .imports
        .iter()
        .any(|import| import.resolution == crate::ImportResolution::BundledGuest);
    if !has_tls || !has_nid {
        return Err(RelinkError::new(
            "synthetic fixture",
            0,
            "trace prerequisites",
            "requires one static FS rewrite and one bundled NID",
        ));
    }
    let executable = crate::fixture_pe::write()?;
    package.manifest.image_sha256 = hash(&executable);
    package.files.retain(|file| file.name != "manifest.json");
    if let Some(file) = package.files.iter_mut().find(|file| file.name == "app.exe") {
        file.bytes = executable;
    }
    let manifest = package
        .manifest
        .to_json()
        .map_err(|error| RelinkError::new("manifest.json", 0, "JSON", error.to_string()))?;
    package.files.push(OutputFile {
        name: "manifest.json".to_owned(),
        bytes: manifest,
    });
    Ok(package)
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
