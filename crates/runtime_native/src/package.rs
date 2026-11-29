use std::collections::{BTreeMap, BTreeSet};

use crate::constants::MAX_MODULES;
use crate::module_image::{self, ModuleImage};
use crate::package_validation::{hex_hash, validate_all};
use crate::{EntryTable, RuntimeError, validate_fallbacks};
use relinker::NativeManifest;

#[derive(Clone, Debug, Default)]
pub struct PackageFiles {
    pub manifest: Vec<u8>,
    pub modules: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct LoadedPackage {
    pub manifest: NativeManifest,
    pub(crate) modules: Vec<ModuleImage>,
}

pub fn load_package(files: &PackageFiles) -> Result<LoadedPackage, RuntimeError> {
    let manifest: NativeManifest = serde_json::from_slice(&files.manifest).map_err(|error| {
        RuntimeError::new(
            "manifest",
            "manifest.json",
            format!("invalid JSON: {error}"),
        )
    })?;
    if manifest.backend != "native" {
        return Err(RuntimeError::new(
            "manifest",
            "backend",
            format!("expected native, found {}", manifest.backend),
        ));
    }
    if manifest.modules.is_empty() || manifest.modules.len() > MAX_MODULES {
        return Err(RuntimeError::new(
            "manifest",
            "modules",
            "invalid module count",
        ));
    }
    validate_fallbacks(&manifest.fallbacks)?;
    let mut names = BTreeSet::new();
    let mut modules = Vec::with_capacity(manifest.modules.len());
    for declared in &manifest.modules {
        if !names.insert(declared.path.clone()) {
            return Err(RuntimeError::new(
                "manifest",
                &declared.path,
                "duplicate module",
            ));
        }
        let bytes = files.modules.get(&declared.output).ok_or_else(|| {
            RuntimeError::new("module file", &declared.output, "not present in package")
        })?;
        if hex_hash(bytes) != declared.sha256 {
            return Err(RuntimeError::new(
                "module hash",
                &declared.output,
                "SHA-256 mismatch",
            ));
        }
        let module = module_image::parse(&declared.output, bytes)?;
        validate_module(declared, &module)?;
        modules.push(module);
    }
    validate_all(&manifest, &modules)?;
    Ok(LoadedPackage { manifest, modules })
}

impl LoadedPackage {
    pub fn entries(&self) -> Result<EntryTable, RuntimeError> {
        let mut table = EntryTable::default();
        for export in &self.manifest.exports {
            table.add_bundled(&export.library, &export.nid, export.address)?;
        }
        Ok(table)
    }

    pub(crate) fn contains_executable(&self, address: u64) -> bool {
        self.modules
            .iter()
            .flat_map(|module| &module.sections)
            .any(|section| {
                section.flags & 1 != 0
                    && address >= section.address
                    && address < section.address + section.bytes.len() as u64
            })
    }
}

fn validate_module(
    declared: &relinker::ModuleManifest,
    module: &ModuleImage,
) -> Result<(), RuntimeError> {
    if declared.selected_base != module.base || declared.entry != module.entry {
        return Err(RuntimeError::new(
            "manifest module",
            &declared.path,
            "base or entry differs from image",
        ));
    }
    if declared.segments.len() != module.sections.len()
        || declared
            .segments
            .iter()
            .zip(&module.sections)
            .any(|(left, right)| {
                left.address != right.address
                    || left.size != right.bytes.len() as u64
                    || left.flags != right.flags
            })
    {
        return Err(RuntimeError::new(
            "manifest module",
            &declared.path,
            "segment table differs from image",
        ));
    }
    Ok(())
}
