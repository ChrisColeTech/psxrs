//! Relink host: it runs the chosen psxrs-build's `relink` (the fake engine copied as
//! `psxrs-build`), from the menu and headless, and says why when it cannot.

mod common;

use common::*;
use psxrs_launcher::constants::{words_build, words_relink as w};
use psxrs_launcher::flows::{Action, App, Outcome};
use psxrs_launcher::model::game::Game;
use psxrs_launcher::model::path_text::from_native;
use psxrs_launcher::services::toolchain::{self, Toolchain};
use psxrs_launcher::ui::chrome::menu_model::{Item, context};
use serde_json::json;
use std::time::Duration;

/// Why Relink host in the context menu is disabled (empty: enabled); None when it is not there.
fn entry(app: &App) -> Option<String> {
    context(app).into_iter().find_map(|item| match item {
        Item::Command {
            enabled,
            why,
            action: Action::Relink,
            ..
        } => {
            assert_eq!(enabled, why.is_empty());
            Some(why)
        }
        _ => None,
    })
}

/// A psxrs-build in `dir`; an `old` one has no `relink`.
fn engine(dir: &str, old: bool) -> String {
    let exe = fake_as(dir, "psxrs-build");
    if old {
        write(&format!("{dir}/old"), b"");
    }
    from_native(&exe)
}

fn check(exe: &str) -> Toolchain {
    toolchain::check(exe, Duration::from_secs(10))
}

/// A built game whose player says it is the old one.
fn game(dir: &str) -> Game {
    let g = Game {
        id: "p".into(),
        ..built_game(dir)
    };
    write(&g.executable(), b"old player");
    g
}

fn image(g: &Game) -> String {
    format!(
        "{}/{}",
        g.data_dir(),
        psxrs_launcher::constants::engine::PSXRS_IMAGE
    )
}

fn shown(app: &App) -> String {
    Vec::from(app.console.lines.clone()).join("\n")
}

#[test]
fn a_build_is_relinked_with_the_chosen_engine() {
    let (_t, dir) = tmp();
    let g = game(&dir);
    let mut app = app_with(&dir, vec![g.clone()]);
    app.tools = check(&engine(&format!("{dir}/px"), false));
    assert_eq!(entry(&app).as_deref(), Some(""));
    app.dispatch(Action::Relink);
    assert!(app.is_building("p"), "a build job: Cancel build, the bar");
    settle(&mut app);
    assert_eq!(app.outcomes, vec![Outcome::Smoke(true)]);
    assert_eq!(app.console.title, w::OUTPUT_COMPLETE);
    assert_eq!(read(&g.executable()), "relinked player");
    assert!(shown(&app).contains("from kept objects: 3") && shown(&app).contains(w::DONE));
    let log = read(&g.build_log());
    assert!(log.contains("@progress\tlink\t1\t1") && log.contains("@result\tok"));
    assert_eq!(app.lib.games[0], g, "the entry is as it was");
}

#[test]
fn a_build_that_needs_a_full_build_says_so_and_keeps_its_player() {
    let (_t, dir) = tmp();
    let g = game(&dir);
    write(&image(&g), b"another image");
    let mut app = app_with(&dir, vec![g.clone()]);
    app.tools = check(&engine(&format!("{dir}/px"), false));
    app.dispatch(Action::Relink);
    settle(&mut app);
    assert_eq!(app.outcomes, vec![Outcome::Smoke(false)]);
    assert_eq!(app.console.title, w::OUTPUT_STOPPED);
    let text = shown(&app);
    let want = "Cannot relink Tetris: its objects no longer match. Build the game in full";
    assert!(text.contains(want), "{text}");
    assert_eq!(read(&g.executable()), "old player");
}

#[test]
fn the_entry_says_why_it_cannot_run() {
    let (_t, dir) = tmp();
    let g = game(&dir);
    let mut app = app_with(&dir, vec![g.clone()]);
    app.tools = Toolchain::default();
    assert_eq!(entry(&app).as_deref(), Some(words_build::NOT_FOUND));
    app.tools_checked = false;
    assert_eq!(entry(&app).as_deref(), Some(w::CHECKING));
    app.tools_checked = true;
    let old = check(&engine(&format!("{dir}/old engine"), true));
    assert!(old.found() && !old.relinks);
    app.tools = old;
    assert_eq!(entry(&app).as_deref(), Some(w::NO_VERB));
    // asked anyway (a headless run): said, and nothing starts
    app.dispatch(Action::Relink);
    assert!(!app.is_building("p"));
    assert_eq!(app.outcomes, vec![Outcome::Smoke(false)]);
    // it can build and play all the same
    assert!(app.build_problem().is_empty() && app.facts_of("p").playable());
    // without a build it is not offered
    std::fs::remove_file(image(&g)).unwrap();
    app.refresh_facts();
    assert_eq!(entry(&app), None);
}

/// psxrs-build is replaced by an older one after it was checked.
#[test]
fn an_engine_that_lost_the_verb_is_named() {
    let (_t, dir) = tmp();
    let g = game(&dir);
    let mut app = app_with(&dir, vec![g.clone()]);
    let exe = engine(&format!("{dir}/px"), false);
    app.tools = check(&exe);
    write(&format!("{dir}/px/old"), b"");
    app.dispatch(Action::Relink);
    settle(&mut app);
    assert_eq!(app.outcomes, vec![Outcome::Smoke(false)]);
    assert!(shown(&app).contains(w::NO_VERB), "{}", shown(&app));
    assert_eq!(read(&g.executable()), "old player");
}

#[test]
fn headless_relink_works_and_says_why_not() {
    let (_t, dir) = tmp();
    let g = game(&dir);
    let run = |psxrs_build: &str| {
        let lib = format!("{dir}/library.json");
        let entry = json!({"id": "p", "title": "Tetris", "source": g.source,
            "builtSource": g.source, "buildDir": g.build_dir, "outputName": "Tetris"});
        let library = json!({"schema": 1, "games": [entry], "psxrsBuild": psxrs_build});
        write(&lib, library.to_string().as_bytes());
        let args = ["--library", &lib, "--select-title", "Tetris", "--relink"];
        let out = psxrs(&format!("{dir}/data"), &args);
        (out.status.code(), text(&out))
    };
    let (code, said) = run(&engine(&format!("{dir}/px"), false));
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(read(&g.executable()), "relinked player");
    let (code, said) = run(&engine(&format!("{dir}/old engine"), true));
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains(w::NO_VERB), "{said}");
    write(&image(&g), b"another image");
    let (code, said) = run(&engine(&format!("{dir}/px"), false));
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("Cannot relink Tetris"), "{said}");
}
