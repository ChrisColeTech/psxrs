use std::collections::BTreeMap;
use std::path::Path;

use runtime_native::{LoadedPackage, PackageFiles, RuntimeError, load_package};

pub(super) fn read(root: &Path) -> Result<LoadedPackage, RuntimeError> {
    let manifest_path = root.join("manifest.json");
    let manifest = std::fs::read(&manifest_path).map_err(|error| {
        RuntimeError::new(
            "package read",
            manifest_path.display().to_string(),
            error.to_string(),
        )
    })?;
    let parsed: relinker::NativeManifest = serde_json::from_slice(&manifest).map_err(|error| {
        RuntimeError::new(
            "manifest",
            manifest_path.display().to_string(),
            error.to_string(),
        )
    })?;
    let mut modules = BTreeMap::new();
    for module in &parsed.modules {
        let path = root.join(&module.output);
        let bytes = std::fs::read(&path).map_err(|error| {
            RuntimeError::new(
                "package read",
                path.display().to_string(),
                error.to_string(),
            )
        })?;
        modules.insert(module.output.clone(), bytes);
    }
    load_package(&PackageFiles { manifest, modules })
}
