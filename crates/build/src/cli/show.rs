//! Developer-only `show`: probe metadata, adapt it to the console-neutral front, run until close.
//! No title runs; the window's input is routed to a pad and the line under the details shows
//! that pad as a title would read it (`show/pad_view.rs`).

pub(super) mod pad_view;

use std::path::Path;

use front::Display;
use front::model::{FrontHost, Key};

use super::pad_route::PadRoute;
use crate::constants::{out, words};

struct ShowHost {
    route: PadRoute,
    view: pad_view::PadView,
}

impl FrontHost for ShowHost {
    fn focus_changed(&mut self, _focused: bool) {}

    fn key_down(&mut self, _key: Key) {}

    fn button_changed(&mut self, _device: &str, button: input::Button, pressed: bool) {
        self.route.button(button, pressed);
    }

    fn motion_changed(&mut self, _device: &str, motion: input::Motion) {
        self.route.motion(motion);
    }

    fn touch_changed(&mut self, x: u32, y: u32, pressed: bool) {
        self.route.touch(x, y, pressed);
    }

    fn quit_requested(&mut self) {}

    fn run_state(&mut self) -> Option<String> {
        Some(self.view.line())
    }

    fn axes_changed(&mut self, _device: &str, axes: input::Axes) {
        self.route.axes(axes);
    }

    fn pad_output(&mut self) -> Option<input::Output> {
        Some(self.route.output())
    }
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
    let route = PadRoute::default();
    let view = pad_view::PadView::open(&route)?;
    front::run(&display, &mut ShowHost { route, view })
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
