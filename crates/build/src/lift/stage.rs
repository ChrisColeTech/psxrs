//! One build stage: generate the C, compile it through the object cache, link the image and
//! the runner, and describe the result as the package's manifest.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use super::model::{self, LiftError, Manifest};
use super::{cache, generate, hash, progress, publish, relink, toolchain, translate};

pub(super) fn build_stage(
    stage: &Path,
    program: &loader::LiftProgram,
    native: &relinker::NativePackage,
    translation: &translate::Translation,
    jobs: usize,
    elapsed: &mut BTreeMap<String, u128>,
) -> Result<Manifest, LiftError> {
    let timer = Instant::now();
    let generated = generate::write(stage, native, translation)?;
    elapsed.insert("generate".to_owned(), timer.elapsed().as_millis());
    progress::report("generate", 1, 1);
    let clang = toolchain::clang()?;
    let identity = toolchain::identity(&clang)?;
    let timer = Instant::now();
    let sources = generated.sources;
    let compiled = cache::compile(&clang, &identity, stage, sources, &generated.index, jobs)?;
    elapsed.insert("compile".to_owned(), timer.elapsed().as_millis());
    let timer = Instant::now();
    let executable = toolchain::images(&clang, stage, &compiled.objects, &generated.functions)?;
    elapsed.insert("link".to_owned(), timer.elapsed().as_millis());
    progress::report("link", 1, 1);
    let output_bytes = std::fs::metadata(&executable)?.len();
    let output_sha256 = hash::file(&executable)?;
    let mut hashes = BTreeMap::new();
    hashes.insert("header".to_owned(), hash::bytes(&generated.header));
    hashes.insert("output".to_owned(), output_sha256.clone());
    let runner = publish::stage_runner(stage)?;
    hashes.insert("runner".to_owned(), hash::file(&runner)?);
    let entry = translation.entry;
    let link = relink::LinkRecord::of(stage, &native.manifest, entry, &identity)?;
    Ok(Manifest {
        link: Some(link),
        cpu: Some(toolchain::CPU_LEVEL.to_owned()),
        schema: 2,
        backend: "lift".to_owned(),
        title_id: program.report.title_id.clone(),
        functions: program.ownership.strong_functions,
        instructions: program.ownership.strong_instructions,
        conservative_functions: program.ownership.conservative_functions,
        conservative_instructions: program.ownership.conservative_instructions,
        excluded_weak_functions: program.ownership.excluded_weak_functions,
        excluded_weak_instructions: program.ownership.excluded_weak_instructions,
        demand_functions: program
            .modules
            .iter()
            .map(|module| module.dynamic_functions.len() as u64)
            .sum(),
        demand_instructions: program
            .modules
            .iter()
            .flat_map(|module| &module.dynamic_functions)
            .map(|function| function.instructions.len() as u64)
            .sum(),
        exclusions: vec![
            model::ExclusionManifest {
                reason: "unqualified-relocation-or-unbounded-indirect-candidate".to_owned(),
                functions: program.ownership.conservative_only_functions,
                instructions: program.ownership.conservative_only_instructions,
            },
            model::ExclusionManifest {
                reason: "outside-fde-symbol-or-next-strong-root-bound".to_owned(),
                functions: 0,
                instructions: program.ownership.outside_metadata_instructions,
            },
        ],
        proven_jump_table_targets: program.ownership.proven_jump_table_targets,
        proven_only_functions: program.ownership.proven_only_functions,
        proven_only_instructions: program.ownership.proven_only_instructions,
        chunks: generated.chunks,
        objects: compiled.objects.len() as u64,
        modules: program.modules.iter().map(Into::into).collect(),
        imports: native
            .manifest
            .imports
            .iter()
            .map(|import| model::ImportManifest {
                requester: import.requester.clone(),
                slot: import.slot,
                nid: import.nid.clone(),
                library: import.library.clone(),
                module: String::new(),
                resolution: import.resolution.clone(),
                provider: import.provider.clone(),
                symbol_kind: import.symbol_kind,
            })
            .collect(),
        exports: native.manifest.exports.clone(),
        runtime: native.manifest.runtime.clone(),
        runtime_modules: native.manifest.modules.clone(),
        unsupported: Vec::new(),
        unlifted_jumps: translation.unlifted,
        resume: translation.resume,
        cache_hits: compiled.hits,
        cache_misses: compiled.misses,
        output_sha256,
        output_bytes,
        hashes,
        elapsed_ms: BTreeMap::new(),
        source: String::new(),
        patch: None,
    })
}
