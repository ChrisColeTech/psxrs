mod cache;
mod generate;
mod hash;
mod model;
mod publish;
mod runner;
mod runner_c;
mod runner_data_c;
mod runner_image_c;
mod runner_transport_c;
mod toolchain;
mod translate;
pub use model::{LiftError, Manifest};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;
pub fn hash_file(path: &Path) -> Result<String, LiftError> {
    hash::file(path)
}
pub fn build(source: &Path, outdir: &Path) -> Result<Manifest, LiftError> {
    let total = Instant::now();
    let mut elapsed = BTreeMap::new();
    let timer = Instant::now();
    let program = loader::load_lift_program(source)?;
    let native_input = relinker::load(source).map_err(|error| LiftError(error.to_string()))?;
    let native =
        relinker::build_lift(&native_input).map_err(|error| LiftError(error.to_string()))?;
    elapsed.insert("load".to_owned(), timer.elapsed().as_millis());
    let timer = Instant::now();
    let translation = translate::translate(&program, &native.manifest.modules)?;
    elapsed.insert("translate".to_owned(), timer.elapsed().as_millis());
    if !translation.unsupported.is_empty() {
        let unsupported = model::unsupported_error(&translation.unsupported);
        return Err(LiftError(format!(
            "strong functions={} instructions={}; excluded weak functions={} instructions={}; {}",
            program.ownership.strong_functions,
            program.ownership.strong_instructions,
            program.ownership.excluded_weak_functions,
            program.ownership.excluded_weak_instructions,
            unsupported.0
        )));
    }
    let stage = publish::staging(outdir)?;
    let result = build_stage(&stage, &program, &native, &translation, &mut elapsed);
    let manifest = match result {
        Ok(manifest) => manifest,
        Err(error) => {
            let _ = std::fs::remove_dir_all(stage);
            return Err(error);
        }
    };
    elapsed.insert("total".to_owned(), total.elapsed().as_millis());
    let mut manifest = Manifest {
        elapsed_ms: elapsed,
        ..manifest
    };
    write_manifest(&stage, &manifest)?;
    publish::commit(&stage, outdir)?;
    manifest.hashes.insert(
        "manifest".to_owned(),
        hash::file(&outdir.join("manifest.json"))?,
    );
    Ok(manifest)
}
fn build_stage(
    stage: &Path,
    program: &loader::LiftProgram,
    native: &relinker::NativePackage,
    translation: &translate::Translation,
    elapsed: &mut BTreeMap<String, u128>,
) -> Result<Manifest, LiftError> {
    let timer = Instant::now();
    let generated = generate::write(stage, native, translation)?;
    elapsed.insert("generate".to_owned(), timer.elapsed().as_millis());
    let clang = toolchain::clang()?;
    let identity = toolchain::identity(&clang)?;
    let timer = Instant::now();
    let compiled = cache::compile(
        &clang,
        &identity,
        stage,
        generated.sources,
        &generated.cache_header,
    )?;
    elapsed.insert("compile".to_owned(), timer.elapsed().as_millis());
    let timer = Instant::now();
    let executable = toolchain::link(&clang, stage, &compiled.objects)?;
    elapsed.insert("link".to_owned(), timer.elapsed().as_millis());
    let output_bytes = std::fs::metadata(&executable)?.len();
    let output_sha256 = hash::file(&executable)?;
    let mut hashes = BTreeMap::new();
    hashes.insert("header".to_owned(), hash::bytes(&generated.header));
    hashes.insert("output".to_owned(), output_sha256.clone());
    let runner = stage_runner(stage)?;
    hashes.insert("runner".to_owned(), hash::file(&runner)?);
    Ok(Manifest {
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
        modules: program
            .modules
            .iter()
            .map(|module| model::ModuleManifest {
                path: module.path.clone(),
                functions: module.functions.len() as u64,
                instructions: module
                    .functions
                    .iter()
                    .map(|function| function.instructions.len() as u64)
                    .sum(),
                resumable_functions: module
                    .functions
                    .iter()
                    .filter(|function| function.resumable)
                    .count() as u64,
                demand_functions: module.dynamic_functions.len() as u64,
                demand_instructions: module
                    .dynamic_functions
                    .iter()
                    .map(|function| function.instructions.len() as u64)
                    .sum(),
                imports: module.imports.len() as u64,
                sha256: module.sha256.clone(),
            })
            .collect(),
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
        cache_hits: compiled.hits,
        cache_misses: compiled.misses,
        output_sha256,
        output_bytes,
        hashes,
        elapsed_ms: BTreeMap::new(),
    })
}

fn stage_runner(stage: &Path) -> Result<std::path::PathBuf, LiftError> {
    let source = std::env::current_exe()?;
    let runner = stage.join("psxrs-lift-run.exe");
    std::fs::copy(source, &runner)?;
    Ok(runner)
}

fn write_manifest(stage: &Path, manifest: &Manifest) -> Result<(), LiftError> {
    let json = serde_json::to_vec_pretty(manifest)
        .map_err(|error| LiftError(format!("manifest serialization failed: {error}")))?;
    std::fs::write(stage.join("manifest.json"), json)?;
    Ok(())
}
