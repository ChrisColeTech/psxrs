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

    pub fn bind_imports<F>(&mut self, mut host: F) -> Result<usize, RuntimeError>
    where
        F: FnMut(&str, &str) -> Result<u64, RuntimeError>,
    {
        let imports = self.manifest.imports.clone();
        for import in &imports {
            let target = match import.resolution {
                relinker::ImportResolution::BundledGuest => self
                    .manifest
                    .exports
                    .iter()
                    .find(|export| {
                        export.library == import.library
                            && export.nid == import.nid
                            && Some(&export.module) == import.provider.as_ref()
                    })
                    .map(|export| export.address)
                    .ok_or_else(|| {
                        RuntimeError::new(
                            "import binding",
                            format!("{}:{}", import.library, import.nid),
                            "declared bundled provider has no matching export",
                        )
                    })?,
                relinker::ImportResolution::HostLibrary | relinker::ImportResolution::Missing => {
                    host(&import.library, &import.nid)?
                }
            };
            if target == 0 {
                return Err(RuntimeError::new(
                    "import binding",
                    format!("{}:{}", import.library, import.nid),
                    "resolved to zero",
                ));
            }
            self.write_import(&import.requester, import.slot, target)?;
        }
        Ok(self.manifest.imports.len())
    }

    fn write_import(
        &mut self,
        requester: &str,
        slot: u64,
        target: u64,
    ) -> Result<(), RuntimeError> {
        let index = self
            .manifest
            .modules
            .iter()
            .position(|module| module.path == requester)
            .ok_or_else(|| RuntimeError::new("import binding", requester, "requester absent"))?;
        let module = self.modules.get_mut(index).ok_or_else(|| {
            RuntimeError::new("import binding", requester, "requester image absent")
        })?;
        let mut written = false;
        for section in &mut module.sections {
            let Some(offset) = slot.checked_sub(section.address) else {
                continue;
            };
            if let Some(bytes) = section
                .bytes
                .get_mut(offset as usize..offset as usize + size_of::<u64>())
            {
                bytes.copy_from_slice(&target.to_le_bytes());
                written = true;
            }
        }
        if written {
            return Ok(());
        }
        Err(RuntimeError::new(
            "import binding",
            format!("{requester}:{slot:#x}"),
            "slot outside requester image",
        ))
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
