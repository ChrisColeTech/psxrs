use crate::RuntimeError;
use crate::package::LoadedPackage;

pub(crate) fn bind_imports<F>(
    package: &mut LoadedPackage,
    mut host: F,
) -> Result<usize, RuntimeError>
where
    F: FnMut(&relinker::ImportPlan) -> Result<u64, RuntimeError>,
{
    let imports = package.manifest.imports.clone();
    for import in &imports {
        let target = match import.resolution {
            relinker::ImportResolution::BundledGuest => package
                .manifest
                .exports
                .iter()
                .find(|export| export.provides(import))
                .map(|export| export.address)
                .ok_or_else(|| {
                    RuntimeError::new(
                        "import binding",
                        format!("{}:{}", import.library, import.nid),
                        "declared bundled provider has no matching export",
                    )
                })?,
            relinker::ImportResolution::HostLibrary | relinker::ImportResolution::Missing => {
                host(import)?
            }
            relinker::ImportResolution::Deferred => {
                return Err(RuntimeError::new(
                    "import binding",
                    format!("{}:{}", import.library, import.nid),
                    "the native backend cannot load a module while the title runs",
                ));
            }
        };
        if target == 0 {
            return Err(RuntimeError::new(
                "import binding",
                format!("{}:{}", import.library, import.nid),
                "resolved to zero",
            ));
        }
        write(
            package,
            &import.requester,
            import.slot,
            &target.wrapping_add_signed(import.addend).to_le_bytes(),
        )?;
    }
    Ok(package.manifest.imports.len())
}

#[cfg(windows)]
pub(crate) fn set_tls_base(package: &mut LoadedPackage, address: u64) -> Result<(), RuntimeError> {
    let slots: Vec<_> = package
        .manifest
        .modules
        .iter()
        .filter_map(|module| module.tls_slot)
        .collect();
    for slot in slots {
        let requester = package
            .manifest
            .modules
            .iter()
            .find(|module| {
                module.segments.iter().any(|segment| {
                    slot >= segment.address && slot + 8 <= segment.address + segment.size
                })
            })
            .map(|module| module.path.clone())
            .ok_or_else(|| RuntimeError::new("TLS slot", format!("{slot:#x}"), "owner absent"))?;
        write(package, &requester, slot, &address.to_le_bytes())?;
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn install_boundary(
    package: &mut LoadedPackage,
    address: u64,
) -> Result<(), RuntimeError> {
    write(package, "startup boundary", address, &[0xcc, 0xc3])
}

fn write(
    package: &mut LoadedPackage,
    requester: &str,
    address: u64,
    value: &[u8],
) -> Result<(), RuntimeError> {
    let mut written = false;
    for section in package
        .modules
        .iter_mut()
        .flat_map(|module| &mut module.sections)
    {
        let Some(offset) = address.checked_sub(section.address) else {
            continue;
        };
        if let Some(bytes) = section
            .bytes
            .get_mut(offset as usize..offset as usize + value.len())
        {
            bytes.copy_from_slice(value);
            written = true;
        }
    }
    written.then_some(()).ok_or_else(|| {
        RuntimeError::new(
            "package write",
            format!("{requester}:{address:#x}"),
            "outside mapped image",
        )
    })
}
