//! The device families a run registers beside the kernel's: the pad, and (as they land) saves,
//! movies and synthesis. One place, so `lift-run` and the static import diff register the same
//! set.

use std::sync::Arc;

use os::{Registry, RegistryError};

/// What a run is given by whoever starts it: where its frames go and the pad it reads.
pub struct Devices {
    pub graphics: Arc<super::graphics::Graphics>,
    pub pad: Arc<os::PadInput>,
}

/// Registers the families over `pad`, the pad the window's input writes. A run without a
/// window passes a pad nothing writes: the title then reads a pad that is not connected.
pub fn register(registry: &mut Registry, pad: Arc<os::PadInput>) -> Result<(), RegistryError> {
    os::register_pad(registry, pad)?;
    os::register_ngs2(registry)
}

/// Overrides where saves are kept (tests, the harness).
const SAVE_DIR_ENV: &str = "PSXRS_SAVE_DIR";
const SAVE_FOLDER: [&str; 2] = ["psxrs", "savedata"];

/// Registers the save family for `title_id` over `vfs`, where mounted save directories
/// appear. Saves live under the player's local application data, so they outlive a rebuild
/// of the game; `PSXRS_SAVE_DIR` puts them elsewhere.
pub fn register_saves(
    registry: &mut Registry,
    vfs: os::Vfs,
    title_id: &str,
) -> Result<(), RegistryError> {
    let root = match std::env::var_os(SAVE_DIR_ENV).filter(|path| !path.is_empty()) {
        Some(path) => std::path::PathBuf::from(path),
        None => {
            let local = std::env::var_os("LOCALAPPDATA").ok_or_else(|| {
                RegistryError::new("save folder", "LOCALAPPDATA", "the variable is not set")
            })?;
            SAVE_FOLDER
                .iter()
                .fold(std::path::PathBuf::from(local), |path, part| {
                    path.join(part)
                })
        }
    };
    let folder = os::SaveFolder {
        root,
        title_id: title_id.to_owned(),
    };
    os::register_save_data(registry, vfs, folder)
}
