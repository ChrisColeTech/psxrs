//! What can be added to the library: a PS4 or PS5 package or game folder (docs/03 §2).

use super::files::is_dir;
use super::source_card::{is_game_folder, is_package};
use crate::constants::words_library as w;
use crate::model::build_layout::build_dir_for;
use crate::model::fill::fill;
use crate::model::game::Game;
use crate::model::names::{output_name_for, title_from_name};
use crate::model::path_text::{absolute, base_name, file_name, suffix};

/// A package by its magic, or a folder by its files; the launcher checks the container's shape
/// only and lets psxrs-build refuse a source it cannot read, by name.
pub fn valid_source(source: &str) -> Result<(), String> {
    if is_game_folder(source) || is_package(source) {
        return Ok(());
    }
    if is_dir(source) {
        return Err(w::NOT_GAME_FOLDER.into());
    }
    if suffix(source) == "pkg" {
        return Err(fill(w::NOT_PACKAGE, &[&file_name(source)]));
    }
    Err(w::NOT_SOURCE.into())
}

/// The title of a source: its folder or file name, tags removed.
pub fn title_for_source(source: &str) -> String {
    title_from_name(&if is_dir(source) {
        file_name(source)
    } else {
        base_name(source)
    })
}

/// A new entry for a source: on macOS built into `<games>/<name>` (or `<Build location>/<name>` when
/// it is set, docs/13 §6); elsewhere into `<source folder>\psxrs\<name>` (or `<Build
/// location>\psxrs\<name>`).
pub fn game_from_source(source: &str, output_root: &str) -> Game {
    let title = title_for_source(source);
    let output_name = output_name_for(&title);
    Game {
        id: uuid::Uuid::new_v4().to_string(),
        source: absolute(source),
        build_dir: build_dir_for(&absolute(source), output_root, &output_name),
        title,
        output_name,
        ..Game::default()
    }
}

/// The entry takes the title its package says (`psxrs-build info`) and the output name and build
/// folder that follow from it; an empty title changes nothing.
pub fn retitle(game: &mut Game, title: &str, output_root: &str) {
    if title.trim().is_empty() {
        return;
    }
    game.title = title.trim().to_string();
    game.output_name = output_name_for(&game.title);
    game.build_dir = build_dir_for(&game.source, output_root, &game.output_name);
}
