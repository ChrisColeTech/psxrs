use std::path::PathBuf;
use std::sync::mpsc::SyncSender;

use input::Button;
use input::formats::scripted::Axis;

/// What a press holds down, or a release lets go of: buttons, and axes with their values (a
/// release uses only which axes they are).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pressed {
    pub buttons: Vec<Button>,
    pub axes: Vec<(Axis, u8)>,
}

impl Pressed {
    /// The names, and with `values` what each axis is set to.
    pub fn text(&self, values: bool) -> String {
        let buttons = self.buttons.iter().map(|button| button.name().to_owned());
        let axes = self.axes.iter().map(|(axis, value)| match values {
            true => format!("{} {value}", axis.name()),
            false => axis.name().to_owned(),
        });
        buttons.chain(axes).collect::<Vec<_>>().join("+")
    }
}

#[derive(Debug)]
pub enum Command {
    Action(super::actions::Action),
    Get(String),
    Status,
    Focus,
    Press {
        pressed: Pressed,
        duration: Option<std::time::Duration>,
    },
    Release(Pressed),
    /// One keyboard key, by the canonical key the keyboard grammar reads (`formats/keyboard.rs`),
    /// pressed or let go as the window's keyboard would send it.
    Key {
        key: u32,
        down: bool,
        duration: Option<std::time::Duration>,
    },
    /// One reading of the pad's motion sensors (`motion`).
    Motion(input::Motion),
    Touch {
        x: u32,
        y: u32,
        pressed: bool,
        duration: Option<std::time::Duration>,
    },
    Capture(PathBuf),
    Help,
    Quit,
    Unsupported(String),
}

pub struct Request {
    pub command: Command,
    pub reply: SyncSender<String>,
}
