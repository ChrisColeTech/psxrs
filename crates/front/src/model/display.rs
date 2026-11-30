use std::path::PathBuf;

/// Console-neutral data the window shows: the title (the caption), the icon, a details line under
/// it (title ID and version, as the package or folder says), and the backend that runs (`shell`
/// for the developer `show`, `lift` for a built game's player).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    pub title: String,
    pub icon_png: Vec<u8>,
    pub data_dir: PathBuf,
    pub details: String,
    pub backend: String,
}
