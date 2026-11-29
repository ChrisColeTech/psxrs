use sha2::{Digest, Sha256};

use crate::constants::{IMAGE_BASE, MANIFEST_SCHEMA};
use crate::layout::{self, LaidOutModule};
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

pub fn build(input: &RelinkInput) -> Result<NativePackage, RelinkError> {
    if input.modules.is_empty() {
        return Err(RelinkError::new("source", 0, "executables", "none present"));
    }
    let mut import_plans = imports::plan(&input.modules)?;
    let mut next = IMAGE_BASE;
    let mut outputs = Vec::with_capacity(input.modules.len());
    let mut patches = Vec::new();
    for module in &input.modules {
        let mut output = layout::select(module, next)?;
        check_overlap(&outputs, &output)?;
        relocation::apply(module, &mut output)?;
        patches.extend(rewrite::apply(module, &mut output)?);
        next = layout::end(&output)?;
        outputs.push(output);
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
    for (index, module) in outputs.iter().enumerate() {
        let name = format!("modules/{index:04}.image");
        let bytes = encode_module(module)?;
        module_manifests.push(ModuleManifest {
            path: module.path.clone(),
            main: module.main,
            original_base: module.original_base,
            selected_base: module.base,
            entry: module.entry,
            tls_slot: module.tls_slot,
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
            main: main.entry,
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

/// Builds a synthetic conversion package whose PE executes every native-link boundary.
pub fn build_trace_fixture(input: &RelinkInput) -> Result<NativePackage, RelinkError> {
    let mut package = build(input)?;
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

fn encode_module(module: &LaidOutModule) -> Result<Vec<u8>, RelinkError> {
    let mut output = Vec::new();
    output.extend_from_slice(b"PSXNAT1\0");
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
        output.extend_from_slice(&segment.flags.to_le_bytes());
        output.extend_from_slice(&segment.bytes);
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
