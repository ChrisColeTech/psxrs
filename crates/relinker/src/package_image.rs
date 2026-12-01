use sha2::{Digest, Sha256};

use crate::constants::{DEFAULT_MAIN_STACK_SIZE, IMAGE_BASE, MANIFEST_SCHEMA};
use crate::layout::{self, LaidOutModule};
use crate::startup_manifest::dynamic_address;
use crate::{
    ModuleManifest, NativeManifest, RelinkError, RelinkInput, RuntimeHooks, SegmentManifest,
    imports, pe, relocation, rewrite,
};

#[derive(Clone, Debug)]
pub struct OutputFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct NativePackage {
    pub files: Vec<OutputFile>,
    pub manifest: NativeManifest,
}

/// The native backend cannot load a module while the title runs, so it has no late modules.
pub fn build(input: &RelinkInput) -> Result<NativePackage, RelinkError> {
    if input.modules.iter().any(|module| module.late) {
        let mut input = input.clone();
        input.modules.retain(|module| !module.late);
        return build_package(&input, true);
    }
    build_package(input, true)
}

pub fn build_lift(input: &RelinkInput) -> Result<NativePackage, RelinkError> {
    build_package(input, false)
}

fn build_package(input: &RelinkInput, native_rewrites: bool) -> Result<NativePackage, RelinkError> {
    if input.modules.is_empty() {
        return Err(RelinkError::new("source", 0, "executables", "none present"));
    }
    let mut import_plans = imports::plan(&input.modules)?;
    let mut next = IMAGE_BASE;
    let mut outputs = Vec::with_capacity(input.modules.len());
    let mut tls_bytes = 0u64;
    for (index, module) in input.modules.iter().enumerate() {
        let mut output = layout::select(module, next)?;
        check_overlap(&outputs, &output)?;
        if let Some(tls) = &mut output.tls {
            tls.module_id = index as u64 + 1;
            tls_bytes =
                crate::startup_manifest::align_tls(tls_bytes + tls.memory_size, tls.alignment)?;
            tls.offset_from_tcb = -(tls_bytes as i64);
        }
        if native_rewrites {
            crate::rewrite_reserve::reserve(module, &mut output)?;
        }
        next = layout::end(&output)?;
        outputs.push(output);
    }
    let exports = crate::plain_exports::collect(&input.modules, &outputs)?;
    let mut patches = Vec::new();
    for (module, output) in input.modules.iter().zip(&mut outputs) {
        relocation::apply(module, output, &exports)?;
        if native_rewrites {
            patches.extend(rewrite::apply(module, output)?);
        }
    }
    imports::relocate_slots(&mut import_plans, &input.modules, &outputs)?;
    let main = outputs
        .iter()
        .find(|module| module.main)
        .ok_or_else(|| RelinkError::new("source", 0, "main executable", "not present"))?;
    let executable = pe::write(main.base)?;
    let mut files = vec![OutputFile {
        name: "app.exe".to_owned(),
        bytes: executable.clone(),
    }];
    let mut module_manifests = Vec::with_capacity(outputs.len());
    for (index, (source, module)) in input.modules.iter().zip(&outputs).enumerate() {
        let name = format!("modules/{index:04}.image");
        let bytes = encode_module(module)?;
        module_manifests.push(ModuleManifest {
            path: module.path.clone(),
            main: module.main,
            original_base: module.original_base,
            selected_base: module.base,
            entry: module.entry,
            tls_slot: module.tls_slot,
            tls: module.tls.clone().map(|mut tls| {
                tls.module_id = index as u64 + 1;
                tls
            }),
            initializer: dynamic_address(source, module, loader::constants::DT_INIT),
            finalizer: dynamic_address(source, module, loader::constants::DT_FINI),
            eh_frame: crate::startup_manifest::eh_frame(source, module)?,
            output: name.clone(),
            sha256: hash(&bytes),
            segments: module
                .segments
                .iter()
                .map(|segment| SegmentManifest {
                    address: segment.mapped_address,
                    size: segment.bytes.len() as u64,
                    flags: segment.flags,
                })
                .collect(),
        });
        files.push(OutputFile { name, bytes });
    }
    let startup = crate::startup_manifest::collect(input, &outputs, &module_manifests)?;
    let manifest = NativeManifest {
        schema: MANIFEST_SCHEMA,
        backend: "native".to_owned(),
        console: input.generation.to_string(),
        title: input.title.clone(),
        title_id: input.title_id.clone(),
        image_sha256: hash(&executable),
        modules: module_manifests,
        exports: crate::manifest_exports::collect(input, &outputs)?,
        imports: import_plans,
        patches,
        fallbacks: rewrite::fallbacks(),
        runtime: RuntimeHooks {
            initializers: startup.initializers,
            finalizers: startup.finalizers,
            main: main.entry,
            process_parameters: startup.process_parameters,
            main_stack_size: DEFAULT_MAIN_STACK_SIZE,
            boundary: startup.boundary,
            ..RuntimeHooks::default()
        },
    };
    let manifest_bytes = manifest
        .to_json()
        .map_err(|error| RelinkError::new("manifest.json", 0, "JSON", error.to_string()))?;
    files.push(OutputFile {
        name: "manifest.json".to_owned(),
        bytes: manifest_bytes,
    });
    Ok(NativePackage { files, manifest })
}

fn encode_module(module: &LaidOutModule) -> Result<Vec<u8>, RelinkError> {
    let mut output = Vec::new();
    output.extend_from_slice(b"PSXNAT3\0");
    output.extend_from_slice(&module.base.to_le_bytes());
    output.extend_from_slice(&module.entry.to_le_bytes());
    output.extend_from_slice(&(module.segments.len() as u32).to_le_bytes());
    for segment in &module.segments {
        let size = u64::try_from(segment.bytes.len()).map_err(|_| {
            RelinkError::new(
                &module.path,
                segment.mapped_address,
                "segment size",
                "overflow",
            )
        })?;
        output.extend_from_slice(&segment.mapped_address.to_le_bytes());
        output.extend_from_slice(&size.to_le_bytes());
        output.extend_from_slice(&(segment.file_size as u64).to_le_bytes());
        output.extend_from_slice(&segment.flags.to_le_bytes());
        let ranges = crate::package_ranges::merge(&segment.patch_ranges);
        output.extend_from_slice(&(ranges.len() as u32).to_le_bytes());
        output.extend_from_slice(&segment.bytes);
        for (start, end) in ranges {
            output.extend_from_slice(&(start as u64).to_le_bytes());
            output.extend_from_slice(&((end - start) as u64).to_le_bytes());
        }
    }
    Ok(output)
}
fn check_overlap(existing: &[LaidOutModule], candidate: &LaidOutModule) -> Result<(), RelinkError> {
    for left in existing {
        for left_segment in &left.segments {
            for right in &candidate.segments {
                let left_end = left_segment.mapped_address + left_segment.bytes.len() as u64;
                let right_end = right.mapped_address + right.bytes.len() as u64;
                if left_segment.mapped_address < right_end && right.mapped_address < left_end {
                    return Err(RelinkError::new(
                        &candidate.path,
                        right.mapped_address,
                        "module layout",
                        format!(
                            "overlaps {} at {:#x}",
                            left.path, left_segment.mapped_address
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
