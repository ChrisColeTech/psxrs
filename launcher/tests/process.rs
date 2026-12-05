//! The running-games watch: a game is matched by its executable's full path, never its name.

mod common;

use common::*;
use psxrs_launcher::model::game::Game;
use psxrs_launcher::model::path_text::{from_native, parent};
use psxrs_launcher::services::platform;

#[test]
fn matches_running_executable_by_full_path() {
    let me = std::env::current_exe().unwrap();
    let path = from_native(&me.to_string_lossy());
    let name = me.file_stem().unwrap().to_string_lossy().into_owned();
    let mine = Game {
        id: "self".into(),
        output_name: name.clone(),
        build_dir: parent(&path),
        ..Game::default()
    };
    let (_t, dir) = tmp();
    let other = Game {
        id: "other".into(),
        output_name: name,
        build_dir: dir,
        ..Game::default()
    };
    let running = platform::find_running_games(&[mine, other.clone()]);
    assert_eq!(running.get("self"), Some(&std::process::id()));
    assert!(!running.contains_key("other"));
    assert!(
        !platform::request_close(std::process::id(), &other.executable()),
        "another path: nothing is asked"
    );
}
