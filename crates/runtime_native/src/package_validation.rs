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
    validate_patches(manifest, modules)
}

fn validate_ranges(modules: &[ModuleImage]) -> Result<(), RuntimeError> {
    let mut ranges = Vec::new();
    for module in modules {
        for section in &module.sections {
            let end = section
                .address
                .checked_add(section.bytes.len() as u64)
                .ok_or_else(|| RuntimeError::new("mapping", "section", "address overflow"))?;
            ranges.push((section.address, end));
        }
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
                    && section.flags & 1 != 0
            });
        if !valid {
            return Err(RuntimeError::new(
                "bundled export",
                format!("{}:{}", export.library, export.nid),
                "address outside executable section",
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
    }
    Ok(())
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

fn validate_patches(
    manifest: &NativeManifest,
    modules: &[ModuleImage],
) -> Result<(), RuntimeError> {
    for patch in &manifest.patches {
        if patch.action != "runtime-dispatch" {
            continue;
        }
        let executable = modules
            .iter()
            .flat_map(|module| &module.sections)
            .any(|section| {
                section.flags & 1 != 0
                    && patch.address >= section.address
                    && patch
                        .address
                        .checked_add(patch.size as u64)
                        .is_some_and(|end| end <= section.address + section.bytes.len() as u64)
            });
        let known = patch.original.starts_with("0f05")
            || patch.original.starts_with("0f34")
            || patch.original.starts_with("cd");
        if patch.size == 0 || !executable || !known {
            return Err(RuntimeError::new(
                "runtime patch",
                format!("{:#x}", patch.address),
                "invalid raw-system dispatch record",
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
