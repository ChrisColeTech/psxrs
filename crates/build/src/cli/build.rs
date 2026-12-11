//! The `build` verb (docs/03): one backend into `--outdir`; with `-o <name>` the lift package goes
//! into `<outdir>\<name>_data` and the player is `<outdir>\<name>.exe` (this program, which plays
//! `<name>_data` when started with no arguments); with `--machine` one closing `@result\tok\t<player or outdir>` or
//! `@result\terror\t<reason>` line. The exit code still decides.

use std::path::Path;

use super::build_args::{self, BuildArgs};
use crate::constants::{out, play, words};

pub fn run(arguments: &[String]) -> i32 {
    let request = match build_args::parse(arguments) {
        Ok(request) => request,
        Err(reason) => {
            if let Some(reason) = reason {
                eprintln!("{}: {reason}", words::PROGRAM);
            }
            eprint!("{}", words::USAGE);
            return out::EXIT_BAD_ARGUMENTS;
        }
    };
    let result = if request.backend == words::BACKEND_LIFT {
        lift(&request)
    } else {
        native(&request.source, &request.outdir)
    };
    match result {
        Ok(output) => {
            if request.machine {
                println!("{}\t{}\t{output}", words::RESULT, words::RESULT_OK);
            }
            out::EXIT_OK
        }
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            if request.machine {
                let reason = error.replace(['\r', '\n'], " ");
                println!("{}\t{}\t{reason}", words::RESULT, words::RESULT_ERROR);
            }
            out::EXIT_FAILED
        }
    }
}

fn native(source: &str, outdir: &str) -> Result<String, String> {
    let (patches, unresolved) = relinker::load(Path::new(source))
        .and_then(|input| relinker::build(&input))
        .and_then(|package| {
            let patches = package.manifest.patches.len();
            let unresolved = package
                .manifest
                .imports
                .iter()
                .filter(|import| import.resolution == relinker::ImportResolution::Missing)
                .count();
            relinker::publish(Path::new(outdir), &package)?;
            Ok((patches, unresolved))
        })
        .map_err(|error| error.to_string())?;
    println!("{} native", words::LABEL_BACKEND);
    println!("{} {outdir}", words::LABEL_OUTPUT);
    println!("{} {patches}", words::LABEL_PATCHES);
    println!("{} {unresolved}", words::LABEL_UNRESOLVED_IMPORTS);
    Ok(outdir.to_owned())
}

fn lift(request: &BuildArgs) -> Result<String, String> {
    let outdir = Path::new(&request.outdir);
    // with a player, the package is its `<name>_data` folder: the build replaces only that, never
    // what else lives in the build folder (the launcher's build log, psxrs.ini, run.log)
    let package = match &request.name {
        Some(name) => outdir.join(format!("{name}{}", play::DATA_SUFFIX)),
        None => outdir.to_path_buf(),
    };
    let manifest = crate::lift::build(Path::new(&request.source), &package, request.options)
        .map_err(|error| error.to_string())?;
    println!("{} lift", words::LABEL_BACKEND);
    println!("{} {}", words::LABEL_OUTPUT, package.display());
    println!("{} {}", words::LABEL_FUNCTIONS, manifest.functions);
    println!("{} {}", words::LABEL_INSTRUCTIONS, manifest.instructions);
    let unlifted = manifest.unlifted_jumps;
    for (label, targets, sites) in [
        (words::LABEL_UNLIFTED, unlifted.targets, unlifted.sites),
        (
            words::LABEL_UNLIFTED_DATA,
            unlifted.data_targets,
            unlifted.data_sites,
        ),
        (
            words::LABEL_UNLIFTED_CALLS,
            unlifted.call_targets,
            unlifted.call_sites,
        ),
    ] {
        println!("{label} {targets} ({} {sites})", words::LABEL_SITES);
    }
    println!("{} {}", words::LABEL_CHUNKS, manifest.chunks);
    println!("{} {}", words::LABEL_OBJECTS, manifest.objects);
    println!("{} {}", words::LABEL_CACHE_HITS, manifest.cache_hits);
    println!("{} {}", words::LABEL_CACHE_MISSES, manifest.cache_misses);
    println!("{} {}", words::LABEL_OUTPUT_HASH, manifest.output_sha256);
    println!("{} {}", words::LABEL_OUTPUT_BYTES, manifest.output_bytes);
    let Some(name) = &request.name else {
        return Ok(request.outdir.clone());
    };
    // the player: this program under the game's name, beside the package folder it plays; on
    // macOS inside `<name>.app` (`bundle.rs`)
    #[cfg(target_os = "macos")]
    return super::bundle::make(outdir, name, Path::new(&request.source))
        .map(|app| app.display().to_string());
    #[cfg(not(target_os = "macos"))]
    let player = outdir.join(crate::constants::host::player(name));
    #[cfg(not(target_os = "macos"))]
    {
        let me = std::env::current_exe().map_err(|error| error.to_string())?;
        std::fs::copy(&me, &player).map_err(|error| format!("{}: {error}", player.display()))?;
        Ok(player.display().to_string())
    }
}
