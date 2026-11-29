use std::path::PathBuf;
use std::sync::mpsc::SyncSender;

use psxrs_input::Button;

#[derive(Debug)]
pub enum Command {
    Status,
    Focus,
    Press {
        buttons: Vec<Button>,
        duration: Option<std::time::Duration>,
    },
    Release(Vec<Button>),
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
