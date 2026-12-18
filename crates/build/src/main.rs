//! psxrs-build: the CLI and the compile and link step. The launcher reaches psxrs only through
//! this executable (docs/00, the one boundary; docs/03, the verbs). The same program is a build's
//! `psxrs-lift-run.exe` (a headless run of the package it sits in) and its player `<name>.exe` (the
//! game's window around a run of `<name>_data` beside it), told apart by name when started with no
//! arguments.

mod cli;
mod constants;
mod lift;
mod services;

/// The GPU command thread makes and frees tens of thousands of small buffers a frame, and the
/// recorder thread frees what it made; with the system heap that was 9 of 38 samples of the
/// command thread at First Light's pier (docs/waves/FLWIN-SPEED.md C3d). Windows only: the
/// Mac's allocator is not the one measured.
#[cfg(windows)]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().ok();
    #[cfg(target_os = "macos")]
    if let Some(folder) = exe.as_deref().and_then(std::path::Path::parent) {
        services::platform::select_packaged_vulkan(folder);
    }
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
        let data = format!("{stem}{}", constants::play::DATA_SUFFIX);
        let package = player_root(std::path::Path::new(&root)).join(data);
        if stem == "psxrs-lift-run" {
            arguments = vec!["lift-run".to_owned(), root];
        } else if stem != constants::words::PROGRAM
            && package.join(constants::play::MANIFEST).is_file()
        {
            arguments = vec!["play".to_owned(), package.display().to_string()];
        }
    }
    let code = cli::run(&arguments);
    std::process::exit(code);
}

/// The folder a player's `<name>_data` is in: the player's own, or, for a player in a macOS
/// bundle (`<name>.app/Contents/MacOS`), the folder the bundle is in (`cli/bundle.rs`).
fn player_root(folder: &std::path::Path) -> std::path::PathBuf {
    let bundle = folder
        .ends_with("Contents/MacOS")
        .then(|| folder.parent().and_then(std::path::Path::parent))
        .flatten()
        .filter(|app| app.extension().is_some_and(|it| it == "app"));
    match bundle.and_then(std::path::Path::parent) {
        Some(outside) => outside.to_path_buf(),
        None => folder.to_path_buf(),
    }
}

#[cfg(test)]
#[path = "tests/player_root.rs"]
mod player_root_tests;
