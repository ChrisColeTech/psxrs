//! Remove from library with "Also delete the build": ticked, the build folder is deleted (saves
//! live apart from builds, so nothing of the player's is in it); unticked, nothing on disk changes;
//! a running game is refused. The package and the saves are never touched.

mod common;

use common::*;
use psxrs_launcher::flows::surface::Surface;
use psxrs_launcher::flows::{Action, App, Outcome};
use psxrs_launcher::model::game::Game;
use std::path::Path;

fn tetris(dir: &str) -> Game {
    Game {
        id: "t".into(),
        title: "Tetris".into(),
        output_name: "Tetris".into(),
        build_dir: format!("{dir}/games/psxrs/Tetris"),
        source: package(&format!("{dir}/games"), "Tetris"),
        ..Game::default()
    }
}

/// A build of Tetris through the fake engine, and the player's settings and log beside it.
fn built(dir: &str) -> App {
    let mut app = app_with(dir, vec![tetris(dir)]);
    app.start_build();
    settle(&mut app);
    assert_eq!(app.outcomes, vec![Outcome::Smoke(true)]);
    let g = app.lib.games[0].clone();
    write(&g.settings_file(), b"[window]\n");
    write(&g.run_log(), b"run: Running the game (lift backend)\n");
    app.outcomes.clear();
    app
}

#[test]
fn ticked_deletes_the_build_only() {
    let (_t, dir) = tmp();
    let mut app = built(&dir);
    let g = app.lib.games[0].clone();
    // the question offers the deletion, ticked, with the build's size
    app.remove_game();
    let Some(Surface::Question { check: Some(c), .. }) = app.surfaces.last() else {
        panic!("no question with a tick box");
    };
    assert!(c.on && c.label.starts_with("Also delete the build (") && c.label.ends_with("MB)"));
    assert_eq!(c.yes_on, Action::ConfirmRemove("t".into(), true));
    app.surfaces.clear();
    app.confirm_remove("t", true);
    assert!(app.lib.games.is_empty() && !Path::new(&g.build_dir).exists());
    let holder = format!("{dir}/games/psxrs");
    assert!(!Path::new(&holder).exists(), "the empty psxrs folder goes");
    assert!(
        Path::new(&g.source).is_file(),
        "the package is never touched"
    );
}

#[test]
fn unticked_leaves_every_file() {
    let (_t, dir) = tmp();
    let mut app = built(&dir);
    let g = app.lib.games[0].clone();
    app.confirm_remove("t", false);
    assert!(app.lib.games.is_empty());
    assert!(Path::new(&g.executable()).is_file());
    assert_eq!(read(&g.settings_file()), "[window]\n");
}

#[test]
fn a_running_game_is_refused() {
    let (_t, dir) = tmp();
    let mut app = built(&dir);
    let g = app.lib.games[0].clone();
    app.running.insert("t".into(), 1);
    app.confirm_remove("t", true);
    assert_eq!(app.lib.games.len(), 1, "the entry stays");
    assert!(Path::new(&g.executable()).is_file());
    assert!(Path::new(&g.run_log()).is_file());
}
