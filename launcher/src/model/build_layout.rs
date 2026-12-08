//! Where a game's build goes: on macOS `<Build location>/<name>` (the `games/` root when none is
//! set, docs/13 §6), elsewhere `<source folder>\psxrs\<name>`, or `<Build location>\psxrs\<name>`
//! when Settings > Build location is set.

#[cfg(target_os = "macos")]
use super::path_text::absolute;
#[cfg(not(target_os = "macos"))]
use super::path_text::parent;
use super::path_text::{from_native, join};
use crate::constants::engine as e;

fn trimmed(path: &str) -> String {
    let mut p = from_native(path);
    while p.len() > 1 && p.ends_with('/') && !p.ends_with(":/") {
        p.pop();
    }
    p
}

/// The `games/` root (docs/13 §6.3): `PSXRS_GAMES_DIR`, else the `games` folder in this repository
/// (the root workspace that holds the launcher, `CARGO_MANIFEST_DIR`'s parent).
#[cfg(target_os = "macos")]
pub fn games_root() -> String {
    if let Ok(dir) = std::env::var(e::ENV_GAMES_DIR)
        && !dir.trim().is_empty()
    {
        return absolute(dir.trim());
    }
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.parent().unwrap_or(manifest);
    absolute(&from_native(&repo.join(e::GAMES_FOLDER).to_string_lossy()))
}

/// The build folder of a new entry. On macOS it is `<base>/<name>` (base = the Build location, else
/// the `games/` root); elsewhere `<base>/psxrs/<name>` (base = the Build location, else the source's
/// folder: a package's folder, or the folder that holds the game folder).
pub fn build_dir_for(source: &str, output_root: &str, output_name: &str) -> String {
    // macOS defaults to the `games/` root, never the source's folder.
    #[cfg(target_os = "macos")]
    let _ = source;
    let base = if output_root.trim().is_empty() {
        #[cfg(target_os = "macos")]
        {
            games_root()
        }
        #[cfg(not(target_os = "macos"))]
        {
            parent(&trimmed(source))
        }
    } else {
        trimmed(output_root)
    };
    #[cfg(target_os = "macos")]
    {
        join(&base, output_name)
    }
    #[cfg(not(target_os = "macos"))]
    {
        join(&join(&base, e::BUILDS_FOLDER), output_name)
    }
}
