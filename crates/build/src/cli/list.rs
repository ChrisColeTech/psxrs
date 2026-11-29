//! The `list` verb: open a package and print every inner file's `/`-separated path, in the
//! tree's own order.

use std::path::Path;

use psxrs_package::services::Opened;

use crate::constants::{out, words};

pub fn run(source: &str) -> i32 {
    let opened = match Opened::open(Path::new(source)) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("{}: {}", words::PROGRAM, error);
            return out::EXIT_FAILED;
        }
    };
    for path in opened.file_paths() {
        println!("{path}");
    }
    out::EXIT_OK
}
