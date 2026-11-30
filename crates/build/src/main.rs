//! psxrs-build: the CLI and, later, the compile and link step. The launcher reaches psxrs only through
//! this executable (docs/00, the one boundary).

mod cli;
mod constants;
mod lift;
mod services;

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let runner = std::env::current_exe()
        .ok()
        .and_then(|path| path.file_stem().map(|value| value.to_owned()))
        .is_some_and(|name| name == "psxrs-lift-run");
    if runner && arguments.is_empty() {
        let root = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|value| value.display().to_string()))
            .unwrap_or_else(|| ".".to_owned());
        arguments = vec!["lift-run".to_owned(), root];
    }
    let code = cli::run(&arguments);
    std::process::exit(code);
}
