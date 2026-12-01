//! Opt-in (`PSXRS_LIFT_PROBE`): a build whose player runs is not relinked, and nothing changes;
//! the game is left running.

use std::process::{Command, Stdio};

use super::package::{build, files};
use crate::constants::relink as words;

#[test]
fn a_running_game_stops_the_relink_by_name() {
    if !super::probe() {
        return;
    }
    let game = build("running", false, true, true);
    let system = std::env::var("SystemRoot").expect("SystemRoot");
    let program = std::path::Path::new(&system).join("System32/PING.EXE");
    std::fs::copy(program, &game.player).expect("a player that runs for a while");
    let mut player = Command::new(&game.player)
        .args(["-n", "60", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .expect("start");
    let before = files(&game.root);
    let result = game.relink();
    let running = player.try_wait().expect("state").is_none();
    let after = files(&game.root);
    player.kill().expect("end the test's own process");
    player.wait().expect("it ended");
    assert!(running, "the relink must not end the game");
    let error = result.expect_err("the game runs");
    assert!(
        error.contains("Game.exe") && error.contains(words::IN_USE),
        "{error}"
    );
    assert!(!error.contains(words::FULL), "{error}");
    assert_eq!(before, after);
    assert_eq!(game.relink(), Ok(Some(3)), "once it is closed");
    assert!(game.play().starts_with("DONE"));
}
