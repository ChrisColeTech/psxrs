mod cache;
pub mod cpu_level;
mod generate;
mod hash;
#[cfg(test)]
#[path = "tests/late_run/mod.rs"]
mod late_run;
mod model;
mod progress;
mod publish;
pub mod relink;
mod resume_points;
#[cfg(all(test, windows))]
#[path = "tests/round_trip/mod.rs"]
mod round_trip;
mod runner;
mod runner_c;
mod runner_data_c;
mod runner_image_c;
#[cfg(not(windows))]
mod runner_macos;
#[cfg(not(windows))]
mod runner_macos_c;
#[cfg(windows)]
mod runner_transport_c;
#[cfg(windows)]
mod runner_unwind_c;
mod runtime;
mod schedule;
mod toolchain;
mod translate;
mod unlifted;
#[cfg(test)]
pub fn runner_header() -> &'static str {
    #[cfg(windows)]
    {
        runner_c::HEADER
    }
    #[cfg(not(windows))]
    {
        runner_macos_c::HEADER
    }
}
pub use hash::file as hash_file;
pub use model::{LiftError, Manifest, Options};
use publish::{stage_runner, write_manifest};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;
pub use toolchain::{clang, identity};
pub fn build(source: &Path, outdir: &Path, options: Options) -> Result<Manifest, LiftError> {
    cache::confine(options)?;
    build_here(source, outdir, options.jobs)
}
/// `build`, without putting this process and its compilers in the build's job.
fn build_here(source: &Path, outdir: &Path, jobs: usize) -> Result<Manifest, LiftError> {
    let total = Instant::now();
    let mut elapsed = BTreeMap::new();
    let timer = Instant::now();
    let program = loader::load_lift_program(source)?;
    let native_input = relinker::load(source).map_err(|error| LiftError(error.to_string()))?;
    let native =
        relinker::build_lift(&native_input).map_err(|error| LiftError(error.to_string()))?;
    elapsed.insert("load".to_owned(), timer.elapsed().as_millis());
    progress::report("load", 1, 1);
    let timer = Instant::now();
    let linked = &native.manifest;
    let translation = translate::translate(&program, &linked.modules, &linked.exports)?;
    elapsed.insert("translate".to_owned(), timer.elapsed().as_millis());
    progress::report("translate", 1, 1);
    if !translation.unsupported.is_empty() {
        return Err(model::unsupported_failure(
            &program.ownership,
            &translation.unsupported,
        ));
    }
    let stage = publish::staging(outdir)?;
    let result = build_stage(&stage, &program, &native, &translation, jobs, &mut elapsed);
    let manifest = match result {
        Ok(manifest) => manifest,
        Err(error) => {
            let _ = std::fs::remove_dir_all(stage);
            return Err(error);
        }
    };
    elapsed.insert("total".to_owned(), total.elapsed().as_millis());
    // The patch folder layered over the source (docs/13 §6.3): the first layer when it is not
    // the source itself. `open_executables` layers the same two folders, so the patch's eboot
    // hides the base's while the base supplies the rest.
    let patch = package::services::layers(source)
        .map_err(|error| LiftError(error.to_string()))?
        .into_iter()
        .next()
        .filter(|path| path != source)
        .map(|path| path.display().to_string());
    let mut manifest = Manifest {
        elapsed_ms: elapsed,
        source: source.display().to_string(),
        patch,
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
    let runner = stage_runner(stage)?;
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
