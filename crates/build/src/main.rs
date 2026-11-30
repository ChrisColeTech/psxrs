//! psxrs-build: the CLI and the compile and link step. The launcher reaches psxrs only through
//! this executable (docs/00, the one boundary; docs/03, the verbs). The same program is a build's
//! `psxrs-lift-run.exe` (a headless run of the package beside it) and its player `<name>.exe` (the
//! game's window around that run), told apart by name when started with no arguments.

mod cli;
mod constants;
mod lift;
mod services;

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().ok();
    let stem = exe
        .as_ref()
        .and_then(|path| path.file_stem())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let root = exe
        .as_ref()
        .and_then(|path| path.parent().map(|value| value.display().to_string()))
        .unwrap_or_else(|| ".".to_owned());
    if arguments.is_empty() {
        let package = std::path::Path::new(&root).join(constants::play::MANIFEST);
        if stem == "psxrs-lift-run" {
            arguments = vec!["lift-run".to_owned(), root];
        } else if stem != constants::words::PROGRAM && package.is_file() {
            arguments = vec!["play".to_owned(), root];
        }
    }
    let code = cli::run(&arguments);
    std::process::exit(code);
}
