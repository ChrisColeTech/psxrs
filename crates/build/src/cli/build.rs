use std::path::Path;

use crate::constants::{compile, out, words};

pub fn run(arguments: &[String]) -> i32 {
    let (fixed, extra) = arguments.split_at(arguments.len().min(5));
    let [source, backend_flag, backend, outdir_flag, outdir] = fixed else {
        eprint!("{}", words::USAGE);
        return out::EXIT_BAD_ARGUMENTS;
    };
    if backend_flag != "--backend" || outdir_flag != "--outdir" {
        eprint!("{}", words::USAGE);
        return out::EXIT_BAD_ARGUMENTS;
    }
    let options = match options(extra) {
        Ok(options) => options,
        Err(reason) => {
            eprintln!("{}: {reason}", words::PROGRAM);
            eprint!("{}", words::USAGE);
            return out::EXIT_BAD_ARGUMENTS;
        }
    };
    match backend.as_str() {
        "native" => native(source, outdir),
        "lift" => lift(source, outdir, options),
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

/// `[--jobs N] [--priority below|normal]`; `PSXRS_JOBS` stands in for `--jobs`.
fn options(extra: &[String]) -> Result<crate::lift::Options, String> {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let mut jobs = match std::env::var(compile::JOBS_ENV) {
        Ok(value) => jobs_value(&value)?,
        Err(_) => cores,
    };
    let mut below_normal = true;
    let mut rest = extra.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match (flag.as_str(), value.as_str()) {
            ("--jobs", value) => jobs = jobs_value(value)?,
            ("--priority", "below") => below_normal = true,
            ("--priority", "normal") => below_normal = false,
            (flag, value) => return Err(format!("unknown option {flag} {value}")),
        }
    }
    Ok(crate::lift::Options { jobs, below_normal })
}

fn jobs_value(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(jobs) if jobs >= 1 => Ok(jobs),
        _ => Err(format!("{} (got {value:?})", words::BAD_JOBS)),
    }
}

fn lift(source: &str, outdir: &str, options: crate::lift::Options) -> i32 {
    match crate::lift::build(Path::new(source), Path::new(outdir), options) {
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
