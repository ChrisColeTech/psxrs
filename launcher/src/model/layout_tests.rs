//! Where builds go: on macOS into the `games/` root (docs/13 §6), elsewhere `<source
//! folder>\psxrs\<name>`, or under the Build location; a built game plays with its source gone.

use super::build_layout::build_dir_for;
#[cfg(target_os = "macos")]
use super::build_layout::games_root;
use super::card_state::{card_state, status_for};
use super::facts::Facts;

#[cfg(target_os = "macos")]
#[test]
fn new_builds_go_into_the_games_root_on_macos() {
    let got = build_dir_for(
        "/Users/chris/games/inFAMOUS-First-Light/CUSA00575",
        "",
        "First Light",
    );
    // Exactly `<games root>/<name>`: no `psxrs` level (a checkout path may itself say `psxrs`).
    assert_eq!(got, format!("{}/First Light", games_root()));
    // a chosen Build location is the base, with no `psxrs` level
    assert_eq!(
        build_dir_for("/dumps/Tetris.pkg", "/Builds", "Tetris"),
        "/Builds/Tetris"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn new_builds_go_to_the_psxrs_folder_beside_the_source_linux() {
    assert_eq!(
        build_dir_for("/dumps/Tetris [v1]/Tetris.pkg", "", "Tetris"),
        "/dumps/Tetris [v1]/psxrs/Tetris"
    );
}

#[cfg(windows)]
#[test]
fn new_builds_go_to_the_psxrs_folder_beside_the_source() {
    assert_eq!(
        build_dir_for("P:/Dumps/Tetris [v1]/Tetris.pkg", "", "Tetris"),
        "P:/Dumps/Tetris [v1]/psxrs/Tetris"
    );
    // a game folder: beside the folder, never inside it
    assert_eq!(
        build_dir_for("E:/Games/PPSA25646/", "", "Tetris"),
        "E:/Games/psxrs/Tetris"
    );
    // the Build location setting is the base instead of the source's folder
    assert_eq!(
        build_dir_for("P:/D/Tetris.pkg", "E:\\Builds\\", "Tetris"),
        "E:/Builds/psxrs/Tetris"
    );
}

#[test]
fn a_built_game_plays_with_its_source_gone() {
    let built = Facts {
        has_build: true,
        source_available: false,
        ..Facts::default()
    };
    assert_eq!(status_for(&built, false, false, false), "Ready to play");
    let s = card_state(&built, false, false, false, true);
    assert!(s.action == "Play" && s.action_enabled && !s.needs_attention);
}
