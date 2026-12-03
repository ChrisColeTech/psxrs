use std::collections::BTreeSet;

use relinker::NativeManifest;
use sha2::{Digest, Sha256};

use crate::RuntimeError;
use crate::module_image::ModuleImage;

pub(crate) fn validate_all(
    manifest: &NativeManifest,
    modules: &[ModuleImage],
) -> Result<(), RuntimeError> {
    validate_ranges(modules)?;
    validate_exports(manifest, modules)?;
    validate_imports(manifest)?;
    validate_tls(manifest, modules)?;
    crate::package_patch_validation::validate(manifest, modules)
}

fn validate_ranges(modules: &[ModuleImage]) -> Result<(), RuntimeError> {
    let mut ranges = Vec::new();
    for module in modules {
        let start = module
            .sections
            .iter()
            .map(|section| section.address)
            .min()
            .ok_or_else(|| RuntimeError::new("mapping", "module", "has no sections"))?;
        let end = module
            .sections
            .iter()
            .map(|section| section.address + section.bytes.len() as u64)
            .max()
            .ok_or_else(|| RuntimeError::new("mapping", "module", "has no sections"))?;
        ranges.push((start, end));
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(RuntimeError::new(
            "mapping",
            "sections",
            "overlapping package ranges",
        ));
    }
    Ok(())
}

fn validate_exports(
    manifest: &NativeManifest,
    modules: &[ModuleImage],
) -> Result<(), RuntimeError> {
    for export in &manifest.exports {
        let valid = modules
            .iter()
            .flat_map(|module| &module.sections)
            .any(|section| {
                export.address >= section.address
                    && export.address < section.address + section.bytes.len() as u64
            });
        if !valid {
            return Err(RuntimeError::new(
                "bundled export",
                format!("{}:{}", export.library, export.nid),
                "address outside mapped section",
            ));
        }
    }
    Ok(())
}

fn validate_imports(manifest: &NativeManifest) -> Result<(), RuntimeError> {
    let module_names: BTreeSet<_> = manifest
        .modules
        .iter()
        .map(|module| module.path.as_str())
        .collect();
    let mut imports = BTreeSet::new();
    for import in &manifest.imports {
        let key = (&import.requester, import.slot, &import.library, &import.nid);
        if !module_names.contains(import.requester.as_str()) || !imports.insert(key) {
            return Err(RuntimeError::new(
                "manifest import",
                format!("{}:{}", import.library, import.nid),
                "unknown requester or duplicate entry",
            ));
        }
        if let Some(provider) = &import.provider
            && !module_names.contains(provider.as_str())
        {
            return Err(RuntimeError::new(
                "manifest import",
                format!("{}:{}", import.library, import.nid),
                format!("unknown provider {provider}"),
            ));
        }
        let requester = manifest
            .modules
            .iter()
            .position(|module| module.path == import.requester)
            .ok_or_else(|| {
                RuntimeError::new(
                    "manifest import",
                    &import.requester,
                    "requester not present",
                )
            })?;
        let mapped_slot = modules_slot(manifest, requester, import.slot);
        if !mapped_slot {
            return Err(RuntimeError::new(
                "manifest import",
                format!("{}:{:#x}", import.requester, import.slot),
                "slot is outside a mapped requester segment",
            ));
        }
        match import.resolution {
            relinker::ImportResolution::BundledGuest if import.provider.is_none() => {
                return Err(RuntimeError::new(
                    "manifest import",
                    format!("{}:{}", import.library, import.nid),
                    "bundled resolution has no provider",
                ));
            }
            relinker::ImportResolution::Missing if import.provider.is_some() => {
                return Err(RuntimeError::new(
                    "manifest import",
                    format!("{}:{}", import.library, import.nid),
                    "missing resolution has a provider",
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn modules_slot(manifest: &NativeManifest, requester: usize, slot: u64) -> bool {
    manifest.modules[requester].segments.iter().any(|segment| {
        // Relocations include PT_SCE_RELRO (read-only after binding). Session binds the
        // package bytes before Mapping applies final permissions; PF_W is not required here.
        slot >= segment.address
            && slot
                .checked_add(8)
                .is_some_and(|end| end <= segment.address + segment.size)
    })
}

fn validate_tls(manifest: &NativeManifest, modules: &[ModuleImage]) -> Result<(), RuntimeError> {
    for (declared, module) in manifest.modules.iter().zip(modules) {
        let Some(slot) = declared.tls_slot else {
            continue;
        };
        let valid = module.sections.iter().any(|section| {
            slot >= section.address
                && slot
                    .checked_add(8)
                    .is_some_and(|end| end <= section.address + section.bytes.len() as u64)
        });
        if !valid {
            return Err(RuntimeError::new(
                "module TLS",
                &declared.path,
                format!("slot {slot:#x} outside module sections"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn hex_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
