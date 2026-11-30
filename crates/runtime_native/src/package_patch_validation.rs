use relinker::NativeManifest;

use crate::RuntimeError;
use crate::module_image::ModuleImage;

pub(crate) fn validate(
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
            || patch.original.starts_with("cd")
            || patch.original == "cc"
            || patch.original == "f1";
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
