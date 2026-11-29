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
        "lift" => lift(source),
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

fn lift(source: &str) -> i32 {
    match loader::census(Path::new(source)) {
        Ok(report) => {
            eprintln!(
                "{}: {}; title={} functions={} instructions={}",
                words::PROGRAM,
                words::LIFT_PIPELINE_BLOCKER,
                report.title_id,
                report.totals.functions,
                report.totals.instructions
            );
            out::EXIT_FAILED
        }
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}
