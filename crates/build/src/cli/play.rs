//! `play <package>` (docs/03): the built game's window, its real metadata (title, title ID,
//! version, icon, read from the source the package was built from), with the lifted package
//! running inside it. A player `<name>.exe` started with no arguments does this for the
//! `<name>_data` package beside it; settings and logs go in a sibling `<package>.host` folder.
//! A test run (`--test-run <folder>`) keeps all of them in its own folder.
//! The window and its run.log say where the run stopped; nothing pretends a frame.

mod closing;
mod panel;
mod run;
mod stop_text;

use std::path::Path;

use front::Display;

use super::run_args::RunArgs;
use crate::constants::{out, play, words};
use crate::lift::Manifest;

pub fn run(arguments: &RunArgs) -> i32 {
    match open(Path::new(&arguments.package), arguments) {
        Ok(()) => out::EXIT_OK,
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}

fn open(root: &Path, arguments: &RunArgs) -> Result<(), String> {
    let test = super::test_run::open(arguments)?;
    let path = root.join(play::MANIFEST);
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if manifest.backend != words::BACKEND_LIFT {
        return Err(format!("{}: backend is not lift", path.display()));
    }
    let game = package::probe(Path::new(&manifest.source)).map_err(|error| error.to_string())?;
    let absolute = std::path::absolute(root).map_err(|error| error.to_string())?;
    let name = absolute
        .file_name()
        .ok_or(play::MANIFEST)?
        .to_string_lossy();
    let folder = absolute.with_file_name(format!("{name}{}", play::HOST_DATA_SUFFIX));
    if test.is_none() {
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    // every process of the run ends with this window, however it closes
    crate::services::platform::confine_children(false)?;
    let mut host = run::RunHost::start(root, &folder, arguments.silent_audio, test.clone())?;
    let display = Display {
        details: super::show::details(&game),
        title: game.title,
        icon_png: game.icon_png,
        data_dir: folder,
        backend: words::BACKEND_LIFT.to_owned(),
    };
    // the window closed: the process ends, and the run's guest process with it
    front::run_with(&display, &mut host, test)
}
