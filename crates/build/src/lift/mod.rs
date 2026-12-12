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
#[cfg(test)]
#[cfg(windows)]
#[path = "tests/round_trip/mod.rs"]
mod round_trip;
mod runner;
mod runner_c;
#[cfg(all(test, target_os = "macos"))]
#[path = "tests/runner_cpu.rs"]
mod runner_cpu;
mod runner_data_c;
#[cfg(all(test, target_os = "macos"))]
#[path = "tests/runner_gfx.rs"]
mod runner_gfx;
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
mod stage;
pub mod title_hooks;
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
use publish::write_manifest;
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
    let result = stage::build_stage(&stage, &program, &native, &translation, jobs, &mut elapsed);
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
