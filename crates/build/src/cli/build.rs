use std::path::Path;

use crate::constants::{out, words};

pub fn run(arguments: &[String]) -> i32 {
    let [source, backend_flag, backend, outdir_flag, outdir] = arguments else {
        eprint!("{}", words::USAGE);
        return out::EXIT_BAD_ARGUMENTS;
    };
    if backend_flag != "--backend" || outdir_flag != "--outdir" {
        eprint!("{}", words::USAGE);
        return out::EXIT_BAD_ARGUMENTS;
    }
    match backend.as_str() {
        "native" => native(source, outdir),
        "lift" => lift(source, outdir),
        _ => {
            eprint!("{}", words::USAGE);
            out::EXIT_BAD_ARGUMENTS
        }
    }
}

fn native(source: &str, outdir: &str) -> i32 {
    let result = relinker::load(Path::new(source))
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
        });
    match result {
        Ok((patches, unresolved)) => {
            println!("{} native", words::LABEL_BACKEND);
            println!("{} {outdir}", words::LABEL_OUTPUT);
            println!("{} {patches}", words::LABEL_PATCHES);
            println!("{} {unresolved}", words::LABEL_UNRESOLVED_IMPORTS);
            out::EXIT_OK
        }
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}

fn lift(source: &str, outdir: &str) -> i32 {
    match crate::lift::build(Path::new(source), Path::new(outdir)) {
        Ok(manifest) => {
            println!("{} lift", words::LABEL_BACKEND);
            println!("{} {outdir}", words::LABEL_OUTPUT);
            println!("{} {}", words::LABEL_FUNCTIONS, manifest.functions);
            println!("{} {}", words::LABEL_INSTRUCTIONS, manifest.instructions);
            println!("{} {}", words::LABEL_CHUNKS, manifest.chunks);
            println!("{} {}", words::LABEL_OBJECTS, manifest.objects);
            println!("{} {}", words::LABEL_CACHE_HITS, manifest.cache_hits);
            println!("{} {}", words::LABEL_CACHE_MISSES, manifest.cache_misses);
            println!("{} {}", words::LABEL_OUTPUT_HASH, manifest.output_sha256);
            println!("{} {}", words::LABEL_OUTPUT_BYTES, manifest.output_bytes);
            out::EXIT_OK
        }
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}
