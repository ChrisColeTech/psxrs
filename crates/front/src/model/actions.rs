use crate::constants::keys::*;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureKind {
    Game,
    FullResolution,
    Window,
    /// Existing harness command: game if available, otherwise the shell window.
    Compatible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Help,
    Fullscreen(Option<bool>),
    Cap(Option<u32>),
    Capture(CaptureKind, Option<PathBuf>),
    Diagnostics,
    Cheats,
    Record,
}

/// Windows virtual-key grammar. A held host key never repeats an action.
pub fn key(key: u16, system: bool, repeat: bool) -> Option<Action> {
    if repeat {
        return None;
    }
    match (key, system) {
        (F1, _) => Some(Action::Help),
        (F3, _) => Some(Action::Capture(CaptureKind::Game, None)),
        (F4, false) => Some(Action::Cap(None)),
        (F5, _) => Some(Action::Diagnostics),
        (F6, _) => Some(Action::Cheats),
        (F7, _) => Some(Action::Record),
        (F8, _) => Some(Action::Capture(CaptureKind::FullResolution, None)),
        (F11, _) | (ENTER, true) => Some(Action::Fullscreen(None)),
        _ => None,
    }
}

pub fn dismiss_help(key: u16, repeat: bool) -> bool {
    !repeat && matches!(key, ESCAPE | F1 | BACKSPACE)
}
