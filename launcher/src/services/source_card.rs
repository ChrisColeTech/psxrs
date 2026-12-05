//! A source (docs/03 §2): its shape, and its card at Add game. The launcher checks the container
//! only (a package's magic, or a game folder's files) and asks `psxrs-build info <source> --icon
//! <png>` for the title, the title ID and the icon; the icon lands in a temporary folder and adding
//! the game copies it into the artwork folder.

use super::files::{exists, is_dir, is_file, make_dir, read_at};
use super::run::run_captured;
use super::toolchain::Toolchain;
use crate::constants::{engine as e, timing};
use crate::model::args;
use crate::model::path_text::{from_native, join, suffix};
use std::time::Duration;

/// What the source's card gave: its icon (a PNG, may be empty), its title and title ID.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceCard {
    pub icon: String,
    pub title: String,
    pub title_id: String,
}

/// A game folder psxrs-build reads: a plain root, or a dump tool's `app0` layout.
pub fn is_game_folder(source: &str) -> bool {
    is_dir(source)
        && e::PSXRS_FOLDER_FILES
            .iter()
            .any(|files| files.iter().all(|f| exists(&join(source, f))))
}

/// A package (`.pkg` starting `\x7FCNT` or `\x7FFIH`).
pub fn is_package(source: &str) -> bool {
    let magic = |head: Vec<u8>| e::PSXRS_PACKAGE_MAGICS.iter().any(|m| head.starts_with(m));
    suffix(source) == "pkg" && read_at(source, 0, 4).is_ok_and(magic)
}

/// `info`'s answer: the value after `label` on its line.
fn value_of(said: &str, label: &str) -> String {
    said.lines()
        .find_map(|l| l.trim_end().strip_prefix(label))
        .map_or(String::new(), |v| v.trim().to_string())
}

/// The source's card, its icon written as `<temp>\psxrs-cards\<id>.png`. None when psxrs-build is
/// not found; psxrs-build's reason when it cannot read the source.
pub fn card(tools: &Toolchain, source: &str, id: &str) -> Option<Result<SourceCard, String>> {
    if !tools.found() {
        return None;
    }
    let dir = join(
        &from_native(&std::env::temp_dir().to_string_lossy()),
        e::CARDS_FOLDER,
    );
    if !make_dir(&dir) {
        return Some(Err(dir));
    }
    let icon = join(&dir, &format!("{id}.png"));
    let asked = run_captured(
        &tools.path,
        &args::info(source, &icon),
        &[],
        Duration::from_millis(timing::PSXRS_INFO_MS),
    );
    Some(match asked {
        None => Err(tools.path.clone()),
        Some((0, said)) => Ok(SourceCard {
            title: value_of(&said, "title: "),
            title_id: value_of(&said, "title id: "),
            icon: if is_file(&icon) { icon } else { String::new() },
        }),
        Some((_, said)) => Err(said.trim().to_string()),
    })
}
