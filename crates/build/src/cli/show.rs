//! Developer-only `show`: probe metadata, adapt it to the console-neutral front, run until close.

use std::path::Path;

use psxrs_front::Display;
use psxrs_front::model::{FrontHost, Key};

use crate::constants::{out, words};

#[derive(Default)]
struct ShowHost;

impl FrontHost for ShowHost {
    fn focus_changed(&mut self, _focused: bool) {}

    fn key_down(&mut self, _key: Key) {}

    fn button_changed(&mut self, _device: &str, _button: psxrs_input::Button, _pressed: bool) {}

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
    let game = psxrs_package::probe(source).map_err(|error| error.to_string())?;
    let display = Display {
        title: game.title,
        icon_png: game.icon_png,
        data_dir: psxrs_front::data_dir(source)?,
    };
    psxrs_front::run(&display, &mut ShowHost)
}
