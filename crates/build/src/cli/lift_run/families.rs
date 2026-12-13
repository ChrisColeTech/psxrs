//! The device families a run registers beside the kernel's: the pad, and (as they land) saves,
//! movies and synthesis. One place, so `lift-run` and the static import diff register the same
//! set.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use os::{Registry, RegistryError};

/// What a run is given by whoever starts it: where its frames go, the pad it reads, whether it
/// opens no audio device, and the test run whose folder holds its saves and data, if it is one.
pub struct Devices {
    pub graphics: Arc<super::graphics::Graphics>,
    pub pad: Arc<os::PadInput>,
    pub silent_audio: bool,
    pub test: Option<Arc<front::TestRun>>,
}

/// Registers the families over `pad`, the pad the window's input writes. A run without a
/// window passes a pad nothing writes: the title then reads a pad that is not connected.
pub fn register(registry: &mut Registry, pad: Arc<os::PadInput>) -> Result<(), RegistryError> {
    os::register_pad(registry, pad)?;
    os::register_ngs2(registry)?;
    os::register_json2(registry)
}

/// Registers the system movie player over `vfs` (where a movie is read from when the title
/// supplies no reader of its own) and this machine's decoders.
pub fn register_movies(registry: &mut Registry, vfs: os::Vfs) -> Result<(), RegistryError> {
    os::register_av_player(registry, vfs)
}

/// Overrides the folder the title's writable mounts live under (tests, the harness).
const DATA_DIR_ENV: &str = "PSXRS_DATA_DIR";
/// The guest mount points a title writes to outside its saves, and the host folder of each.
/// `/download0` is the download data a title declares (GTA VI's `param.json`
/// `downloadDataSize`; rps5e `ps5hle/app_content.rs:33`); a title without never names it.
const STORAGE: [(&str, &str); 4] = [
    ("/data", "data"),
    ("/temp", "temp"),
    ("/temp0", "temp"),
    ("/download0", "download"),
];

/// Serves `/data`, `/temp`, `/temp0` and `/download0` read-write from `<root>\data\<title id>`,
/// `<root>\temp\<title id>` and `<root>\download\<title id>`, where the root is `own` (a test
/// run's folder), or without one `PSXRS_DATA_DIR` or `<local_data>/psxrs`. Nothing is
/// emptied between runs.
pub fn mount_storage(
    vfs: &os::Vfs,
    title_id: &str,
    own: Option<&Path>,
) -> Result<(), RegistryError> {
    let failed = |what: &str, detail: String| RegistryError::new("title storage", what, detail);
    if title_id.is_empty() || !title_id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(failed(title_id, "not a title id".to_owned()));
    }
    let root = match given(own, DATA_DIR_ENV) {
        Some(path) => path,
        None => local_data()
            .map(|local| local.join(SAVE_FOLDER[0]))
            .map_err(|variable| failed(variable, NOT_SET.to_owned()))?,
    };
    for (point, folder) in STORAGE {
        let host = root.join(folder).join(title_id);
        std::fs::create_dir_all(&host)
            .map_err(|error| failed(point, format!("{}: {error}", host.display())))?;
        if !vfs.add_mount(point, Arc::new(os::HostStore::new(host)))? {
            return Err(failed(point, "the mount point is taken".to_owned()));
        }
    }
    Ok(())
}

/// Overrides where saves are kept (tests, the harness).
const SAVE_DIR_ENV: &str = "PSXRS_SAVE_DIR";
pub const SAVE_FOLDER: [&str; 2] = ["psxrs", "savedata"];

pub(in crate::cli) fn attach_choices(
    kernel: &os::KernelServices,
    pad: Arc<os::PadInput>,
    test: &Path,
) {
    kernel.attach_save_choices(pad, test.join(SAVE_FOLDER[1]), valid_icon);
}

/// Bound decompression before using the front's full icon decoder.
fn valid_icon(bytes: &[u8]) -> bool {
    let Some(header) = bytes.get(..25) else {
        return false;
    };
    if &header[..16] != b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR" || header[24] != 8 {
        return false;
    }
    let mut size = header[16..24]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_be_bytes(*b));
    let Some((w, h)) = size.next().zip(size.next()) else {
        return false;
    };
    (1..=1024).contains(&w) && (1..=1024).contains(&h) && front::icon_size(bytes) == Ok((w, h))
}

/// The folder a test run has, or the one a variable names.
fn given(own: Option<&Path>, variable: &str) -> Option<PathBuf> {
    let named = || std::env::var_os(variable).filter(|path| !path.is_empty());
    own.map(Path::to_path_buf)
        .or_else(|| named().map(PathBuf::from))
}

/// Registers the save family for `title_id` over `vfs`, where mounted save directories
/// appear. Saves live under the player's local application data, so they outlive a rebuild
/// of the game; `PSXRS_SAVE_DIR` puts them elsewhere, and a test run keeps them in `own`.
pub fn register_saves(
    registry: &mut Registry,
    vfs: os::Vfs,
    title_id: &str,
    own: Option<&Path>,
) -> Result<(), RegistryError> {
    let folder = os::SaveFolder {
        root: save_root(own)?,
        title_id: title_id.to_owned(),
    };
    os::register_save_data(registry, vfs, folder)
}

/// Where saves are kept: in `own` before anything else.
fn save_root(own: Option<&Path>) -> Result<PathBuf, RegistryError> {
    let own = own.map(|folder| folder.join(SAVE_FOLDER[1]));
    if let Some(path) = given(own.as_deref(), SAVE_DIR_ENV) {
        return Ok(path);
    }
    let local =
        local_data().map_err(|variable| RegistryError::new("save folder", variable, NOT_SET))?;
    let join = |path: PathBuf, part: &&str| path.join(part);
    Ok(SAVE_FOLDER.iter().fold(local, join))
}

const NOT_SET: &str = "the variable is not set";

/// The variable that names the user's local application data, and the folder below it:
/// `%LOCALAPPDATA%` on Windows; `$HOME` + `Library/Application Support` on macOS (docs/13 §4.8).
pub(crate) fn local_place() -> (&'static str, &'static str) {
    #[cfg(windows)]
    let (variable, below) = ("LOCALAPPDATA", "");
    #[cfg(not(windows))]
    let (variable, below) = ("HOME", "Library/Application Support");
    (variable, below)
}

/// The user's local application data, where a player keeps saves and a title's storage, or the
/// variable that should name it (`local_place`).
fn local_data() -> Result<PathBuf, &'static str> {
    let (variable, below) = local_place();
    let named = std::env::var_os(variable).filter(|value| !value.is_empty());
    named
        .map(|value| PathBuf::from(value).join(below))
        .ok_or(variable)
}

#[cfg(test)]
#[path = "tests/families.rs"]
mod tests;
