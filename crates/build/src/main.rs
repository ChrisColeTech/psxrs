//! psxrs-build: the CLI and, later, the compile and link step. The launcher reaches psxrs only through
//! this executable (docs/00, the one boundary).

mod cli;
mod constants;
mod lift;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let code = cli::run(&arguments);
    std::process::exit(code);
}
