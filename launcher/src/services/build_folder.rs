//! Remove from library with "Also delete the build": the build folder's size, and its deletion.
//! psxrs keeps saves apart from builds (`%LOCALAPPDATA%\psxrs\savedata`), so nothing in the
//! build folder is the player's to keep: the player, its package, its settings and logs.

use super::files::is_dir;
use crate::constants::engine as e;
use crate::model::game::Game;
use crate::model::path_text::{absolute, file_name, native, parent, same_path};
use std::path::Path;

pub fn folder_size(path: &str) -> u64 {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(m) if m.is_dir() => folder_size(&entry.path().to_string_lossy()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Deletes the game's build folder, only it: refused when it holds the source, has no build of
/// this game in it, or is a drive's root. A `psxrs` folder left empty above it goes too.
pub fn delete_build(game: &Game) -> Result<(), String> {
    let dir = absolute(&game.build_dir);
    let source = absolute(&game.source);
    let holds_source = !game.source.is_empty()
        && (same_path(&dir, &source) || source.starts_with(&format!("{dir}/")));
    let ours = is_dir(&game.data_dir()) || Path::new(&game.executable()).is_file();
    if holds_source || !ours || same_path(&parent(&dir), &dir) {
        return Err(format!("{}{}", e::NOT_A_BUILD, native(&dir)));
    }
    std::fs::remove_dir_all(&dir).map_err(|err| format!("{}: {err}", native(&dir)))?;
    let holder = parent(&dir);
    if file_name(&holder) == e::BUILDS_FOLDER {
        let _ = std::fs::remove_dir(&holder);
    }
    Ok(())
}
