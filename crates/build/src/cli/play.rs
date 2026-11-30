//! `play <package>` (docs/03): the built game's window, its real metadata (title, title ID,
//! version, icon, read from the source the package was built from), with the lifted package
//! running inside it. A player `<name>.exe` started with no arguments does this for its folder.
//! The window and its run.log say where the run stopped; nothing pretends a frame.

mod run;

use std::path::Path;

use front::Display;

use crate::constants::{out, play, words};
use crate::lift::Manifest;

pub fn run(root: &str) -> i32 {
    match open(Path::new(root)) {
        Ok(()) => out::EXIT_OK,
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}

fn open(root: &Path) -> Result<(), String> {
    let path = root.join(play::MANIFEST);
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if manifest.backend != words::BACKEND_LIFT {
        return Err(format!("{}: backend is not lift", path.display()));
    }
    let game = package::probe(Path::new(&manifest.source)).map_err(|error| error.to_string())?;
    // every process of the run ends with this window, however it closes
    crate::services::platform::confine_children(false)?;
    let mut host = run::RunHost::start(root);
    let display = Display {
        details: super::show::details(&game),
        title: game.title,
        icon_png: game.icon_png,
        data_dir: root.to_path_buf(),
        backend: words::BACKEND_LIFT.to_owned(),
    };
    let shown = front::run(&display, &mut host);
    host.stop();
    shown
}
