use std::path::Path;

use crate::constants::{out, words};

pub fn run(source: &str, output: &str) -> i32 {
    let result = relinker::load(Path::new(source))
        .and_then(|input| relinker::build(&input))
        .and_then(|package| {
            let patch_count = package.manifest.patches.len();
            let unresolved = package
                .manifest
                .imports
                .iter()
                .filter(|import| import.resolution == relinker::ImportResolution::Missing)
                .count();
            relinker::publish(Path::new(output), &package)?;
            Ok((patch_count, unresolved))
        });
    match result {
        Ok((patches, unresolved)) => {
            println!("{} native", words::LABEL_BACKEND);
            println!("{} {output}", words::LABEL_OUTPUT);
            println!("{} {patches}", words::LABEL_PATCHES);
            println!("{} {unresolved}", words::LABEL_UNRESOLVED_IMPORTS);
            out::EXIT_OK
        }
        Err(error) => {
            eprintln!("{}: {}", words::PROGRAM, error);
            out::EXIT_FAILED
        }
    }
}
