//! The library: its games and the launcher's settings (`library.json`, schema 1).

use super::game::Game;
use crate::constants::theme::DEFAULT_ACCENT;
use serde_json::{Map, Value};

/// Where this launcher's window was.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowPlacement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

/// The build output panel: shown, docked at the bottom or the right, its size.
#[derive(Clone, Debug, PartialEq)]
pub struct ConsolePanel {
    pub visible: bool,
    pub right: bool,
    /// popped out into a window of its own
    pub floating: bool,
    pub size: f32,
}
impl Default for ConsolePanel {
    fn default() -> Self {
        ConsolePanel {
            visible: false,
            right: false,
            floating: false,
            size: crate::constants::layout::CONSOLE_DEFAULT,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    pub path: String,
    pub output_root: String,
    /// psxrs-build chosen in Settings or with `--psxrs-build` (`"psxrsBuild"`); empty: found
    pub psxrs_build: String,
    pub jobs: i64,
    pub view_mode: i64,
    pub cover_width: i64,
    pub show_background: bool,
    pub color_mode: String,
    pub accent_color: String,
    pub window: Option<WindowPlacement>,
    pub console: ConsolePanel,
    pub games: Vec<Game>,
    pub extra: Map<String, Value>,
}

impl Library {
    pub fn new(path: &str) -> Library {
        Library {
            path: path.to_string(),
            output_root: String::new(),
            psxrs_build: String::new(),
            jobs: 8,
            view_mode: 0,
            cover_width: 180,
            show_background: true,
            color_mode: "dark".into(),
            accent_color: DEFAULT_ACCENT.into(),
            window: None,
            console: ConsolePanel::default(),
            games: Vec::new(),
            extra: Map::new(),
        }
    }
    pub fn find(&self, id: &str) -> Option<&Game> {
        self.games.iter().find(|g| g.id == id)
    }
    pub fn find_mut(&mut self, id: &str) -> Option<&mut Game> {
        self.games.iter_mut().find(|g| g.id == id)
    }
}
