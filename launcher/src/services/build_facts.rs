//! What the disk says about a game's build (docs/03 §4): the player, the lifted image and the
//! manifest; its log; its saves.

use super::files::{is_dir, is_file, list};
use crate::constants::engine as e;
use crate::model::facts::Facts;
use crate::model::game::Game;
use crate::model::path_text::{from_native, join, same_path};

/// Its player is there with the lifted image and the manifest in its data folder, the build
/// finished and was made from its source (or it has none).
pub fn has_build(g: &Game) -> bool {
    let data = |name: &str| is_file(&join(&g.data_dir(), name));
    !g.build_incomplete
        && !g.build_dir.is_empty()
        && !g.output_name.is_empty()
        && is_file(&g.executable())
        && data(e::PSXRS_IMAGE)
        && data(e::PSXRS_MANIFEST)
        && (g.source.is_empty() || same_path(&g.built_source, &g.source))
}

pub fn source_available(g: &Game) -> bool {
    super::files::exists(&g.source)
}

pub fn facts(g: &Game) -> Facts {
    Facts {
        has_build: has_build(g),
        source_available: source_available(g),
        build_incomplete: g.build_incomplete,
    }
}

/// The player's `run.log` is there (the game has been played since it was built).
pub fn has_log(g: &Game) -> bool {
    is_file(&g.run_log())
}

/// Where psxrs keeps saves: `PSXRS_SAVE_DIR`, else `%LOCALAPPDATA%\psxrs\savedata` (the player's
/// `save_root`); empty when neither is known.
pub fn save_root() -> String {
    if let Ok(dir) = std::env::var(e::ENV_SAVE_DIR)
        && !dir.trim().is_empty()
    {
        return from_native(dir.trim());
    }
    dirs::data_local_dir().map_or(String::new(), |base| {
        let path = e::SAVES_FOLDER.iter().fold(base, |p, part| p.join(part));
        from_native(&path.to_string_lossy())
    })
}

/// The game's save folder: `<save root>\<user>\<title id>`, the first user's that exists; empty
/// when the game has saved nothing yet (or its title ID is not known).
pub fn save_dir(g: &Game, root: &str) -> String {
    if g.title_id.is_empty() || root.is_empty() {
        return String::new();
    }
    list(root)
        .into_iter()
        .filter(|(_, folder)| *folder)
        .map(|(user, _)| join(&join(root, &user), &g.title_id))
        .find(|dir| is_dir(dir))
        .unwrap_or_default()
}
