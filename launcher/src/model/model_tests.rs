//! The model's rules: paths, JSON, filters, statuses, names, psxrs-build's lines.

use super::card_state::{card_state, status_for};
use super::doctor;
use super::facts::Facts;
use super::filter::LibraryFilter;
use super::game::Game;
use super::game_json;
use super::names::{output_name_for, title_from_name};
use super::output_lines::{progress, result_error};
use super::path_text::{clean, same_path, suffix};
use super::qtjson;
use serde_json::json;

#[test]
fn path_formatting_does_not_invalidate_build() {
    #[cfg(windows)]
    {
        assert!(same_path("P:\\Games\\Title.pkg", "P:/Games/Title.pkg"));
        assert_eq!(clean("D:\\x\\..\\y\\"), "D:/y");
        assert_eq!(clean("D:/"), "D:/");
        assert_eq!(super::path_text::parent("D:/a"), "D:/");
        assert_eq!(super::path_text::native("D:/a b/c"), "D:\\a b\\c");
    }
    assert!(same_path("", "") && !same_path("", "x"));
    assert_eq!(clean("a/b/../c//d/."), "a/c/d");
    assert_eq!(suffix("x/a.PKG"), "pkg");
}

#[test]
fn json_writer_sorts_and_indents() {
    let v: serde_json::Value =
        serde_json::from_str(r#"{"b":[],"a":{"x":1,"y":[1,"z"]},"s":"D:\\a \"q\""}"#).unwrap();
    let want = "{\n    \"a\": {\n        \"x\": 1,\n        \"y\": [\n            1,\n            \
                \"z\"\n        ]\n    },\n    \"b\": [\n    ],\n    \"s\": \"D:\\\\a \\\"q\\\"\"\n}\n";
    assert_eq!(qtjson::to_string(&v), want);
}

#[test]
fn search_and_filters_combine() {
    let game = Game {
        title: "Tetris Forever".into(),
        source: "P:/Tetris.pkg".into(),
        ..Game::default()
    };
    let f = Facts::default();
    let mut filter = LibraryFilter {
        text: "TETR".into(),
        state: 2,
        source: 1,
    };
    assert!(filter.matches(&game, &f, false, false));
    assert_eq!(filter.active_count(), 3);
    filter.source = 2;
    assert!(!filter.matches(&game, &f, false, false));
    filter.source = 1;
    filter.state = 3;
    assert!(!filter.matches(&game, &f, false, false));
    assert!(filter.matches(&game, &f, true, false));
    filter.state = 2;
    assert!(!filter.matches(&game, &f, false, true));
    filter.state = 1;
    assert!(!filter.matches(&game, &f, false, false));
    filter = LibraryFilter::default();
    assert!(filter.matches(&game, &f, false, false));
    assert_eq!(filter.active_count(), 0);
    let folder = Game {
        source: "E:/Games/PPSA25646".into(),
        ..game
    };
    let folders = LibraryFilter {
        source: 2,
        ..LibraryFilter::default()
    };
    assert!(folders.matches(&folder, &f, false, false));
}

#[test]
fn per_card_action_targets_correct_operation() {
    let f = Facts {
        source_available: true,
        ..Facts::default()
    };
    let s = card_state(&f, false, false, false, true);
    assert_eq!(s.action, "Build");
    assert!(s.needs_attention && s.action_enabled);
    assert!(!card_state(&f, false, false, true, true).action_enabled);
    assert!(!card_state(&f, false, false, false, false).action_enabled);
    let s = card_state(&f, true, false, true, true);
    assert!(s.action == "Stop" && s.action_enabled);
    let s = card_state(&f, false, true, true, true);
    assert!(s.action == "Cancel build" && s.action_enabled);
    let built = Facts {
        has_build: true,
        ..Facts::default()
    };
    let s = card_state(&built, false, false, false, true);
    assert!(s.status == "Ready to play" && s.action_enabled && !s.needs_attention);
    assert_eq!(status_for(&built, false, false, false), "Ready to play");
}

#[test]
fn names_and_folders() {
    assert_eq!(
        output_name_for("Pok\u{e9}mon Legends - Arceus (1G+1U)"),
        "Pokemon Legends - Arceus 1G1U"
    );
    assert_eq!(output_name_for("\u{30bc}\u{30eb}\u{30c0}"), "Game");
    assert_eq!(title_from_name("My Game [v1]"), "My Game");
    assert_eq!(title_from_name("[x]"), "Untitled game");
}

#[test]
fn a_game_round_trips_and_keeps_unknown_keys() {
    let entry = json!({"id": "t", "title": "Tetris Forever", "source": "E:/T.pkg",
        "buildDir": "E:/psxrs/Tetris", "outputName": "Tetris", "workers": 99,
        "titleId": "PPSA25646", "mine": [1]});
    let g = game_json::from_json(&entry);
    assert_eq!((g.workers, g.title_id.as_str()), (64, "PPSA25646"));
    assert_eq!(g.format(), "PKG");
    assert!(g.executable().starts_with("E:/psxrs/Tetris/Tetris"));
    assert_eq!(g.host_dir(), "E:/psxrs/Tetris/Tetris_data.host");
    assert_eq!(g.run_log(), "E:/psxrs/Tetris/Tetris_data.host/run.log");
    let back = game_json::to_json(&g);
    assert_eq!(
        (back["mine"].clone(), back["workers"].clone()),
        (json!([1]), json!(64))
    );
    assert_eq!(back["titleId"], "PPSA25646");
}

#[test]
fn psxrs_build_lines() {
    assert_eq!(
        progress("@progress\tcompile\t3\t9"),
        Some(("Compiling native code".into(), 3, 9))
    );
    assert_eq!(
        progress("@progress\tload\t1\t1"),
        Some(("Opening the game".into(), 1, 1))
    );
    assert_eq!(progress("@result\tok\tx"), None);
    assert_eq!(progress("compiled 4/10"), None);
    assert_eq!(
        result_error("@result\terror\tE:/T.pkg: offset 0x10: not a package"),
        Some("E:/T.pkg: offset 0x10: not a package")
    );
    assert_eq!(result_error("@result\tok\tE:/x.exe"), None);
}

#[test]
fn doctor_checks() {
    let d = doctor::parse(
        "ok   compiler (lift builds): clang 21\r\n     note\r\nFAIL free memory for compilers: \
         1 GB\r\n",
        1,
    );
    assert_eq!((d.checks.len(), d.failed()), (2, 1));
    assert!(!d.ok());
    assert_eq!(d.notes, vec!["note".to_string()]);
    assert_eq!(d.checks[1].text, "free memory for compilers: 1 GB");
    assert!(d.text().contains("\u{2717} free memory"));
    assert!(doctor::parse("ok   one\n", 0).ok());
    assert!(
        !doctor::parse("psxrs-build: unknown verb\n", 2)
            .error
            .is_empty()
    );
}
