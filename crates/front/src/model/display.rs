use std::path::PathBuf;

/// Console-neutral data needed by the P1 shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    pub title: String,
    pub icon_png: Vec<u8>,
    pub data_dir: PathBuf,
}
