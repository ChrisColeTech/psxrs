use super::execution_access::AccessLease;
use super::execution_dynamic::DynamicMappings;
use crate::{LoadedPackage, RuntimeError};

pub(crate) fn prepare(
    package: &LoadedPackage,
    registry: &os::Registry,
    dynamic: DynamicMappings,
    graphics: Option<&crate::graphics::GraphicsSetup>,
) -> Result<(os::Registry, AccessLease), RuntimeError> {
    let ranges = package
        .modules
        .iter()
        .flat_map(|module| &module.sections)
        .map(|section| {
            (
                section.address,
                section.address + section.bytes.len() as u64,
            )
        })
        .collect();
    if graphics.is_some() {
        let (direct, flexible) = crate::package_startup::memory_sizes(package)?;
        dynamic.reserve(
            direct
                .checked_add(flexible)
                .ok_or_else(|| RuntimeError::new("native arena", "budget", "size overflow"))?,
        )?;
    }
    let access = AccessLease::new(ranges, dynamic);
    let mut registry = registry.clone();
    let failed = |error: os::RegistryError| {
        RuntimeError::new("native session", "registry", error.to_string())
    };
    if let Some(graphics) = graphics {
        graphics
            .register(
                &mut registry,
                access.0.clone(),
                package.manifest.runtime.process_parameters,
            )
            .map_err(failed)?;
    }
    // Bind missing identities only after every real family has had its registration turn.
    for import in &package.manifest.imports {
        if import.symbol_kind == 2
            && import.resolution != relinker::ImportResolution::BundledGuest
            && !registry.contains(&import.library, &import.nid)
        {
            let name = os::nid_name(&import.library, &import.nid).unwrap_or(&import.nid);
            registry
                .register_unimplemented(&import.library, &import.nid, name)
                .map_err(failed)?;
        }
    }
    Ok((registry, access))
}
