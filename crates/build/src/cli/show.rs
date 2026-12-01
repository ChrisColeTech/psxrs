//! Developer-only `show`: probe metadata, adapt it to the console-neutral front, run until close.

use std::path::Path;

use front::Display;
use front::model::{FrontHost, Key};

use crate::constants::{out, words};

#[derive(Default)]
struct ShowHost;

impl FrontHost for ShowHost {
    fn focus_changed(&mut self, _focused: bool) {}

    fn key_down(&mut self, _key: Key) {}

    fn button_changed(&mut self, _device: &str, _button: input::Button, _pressed: bool) {}

    fn touch_changed(&mut self, _x: u32, _y: u32, _pressed: bool) {}

    fn quit_requested(&mut self) {}
}

pub fn run(source: &str) -> i32 {
    match show(Path::new(source)) {
        Ok(()) => out::EXIT_OK,
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}

fn show(source: &Path) -> Result<(), String> {
    let game = package::probe(source).map_err(|error| error.to_string())?;
    let display = Display {
        details: details(&game),
        title: game.title,
        icon_png: game.icon_png,
        data_dir: front::data_dir(source)?,
        backend: words::BACKEND_SHELL.to_owned(),
    };
    front::run(&display, &mut ShowHost)
}

/// The window's line under the icon: the title ID and version the package or folder carries.
pub fn details(game: &package::Game) -> String {
    format!(
        "{}  ·  {} {}",
        game.title_id,
        words::LABEL_VERSION,
        game.version
    )
}
