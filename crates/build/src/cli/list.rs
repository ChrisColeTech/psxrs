//! The `list` verb: open a package and print every inner file's `/`-separated path, in dirent
//! order.

use std::path::Path;

use psxrs_package::services::Pkg4;

use crate::constants::{out, words};

pub fn run(source: &str) -> i32 {
    let package = match Pkg4::open(Path::new(source)) {
        Ok(package) => package,
        Err(error) => {
            eprintln!("{}: {}", words::PROGRAM, error);
            return out::EXIT_FAILED;
        }
    };
    for file in package.files() {
        println!("{}", file.path);
    }
    out::EXIT_OK
}
