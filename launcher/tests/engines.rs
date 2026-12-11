//! psxrs-build (docs/03): where it is found, what its status says, how the choice is saved, and how
//! a source is imported and built through the fake engine. No contract number gates anything.

mod common;

use common::*;
use psxrs_launcher::constants::words_build;
use psxrs_launcher::model::path_text::same_path;
use psxrs_launcher::services::toolchain::{self, Toolchain};
use std::time::Duration;

const EXE: &str = std::env::consts::EXE_SUFFIX;

#[test]
fn psxrs_build_is_found_by_variable_then_choice_then_beside_the_launcher() {
    let (_t, dir) = tmp();
    let (a, b, c) = (
        fake_as(&format!("{dir}/env"), "psxrs-build"),
        fake_as(&format!("{dir}/chosen"), "psxrs-build"),
        fake_as(&format!("{dir}/release"), "psxrs-build"),
    );
    let beside = format!("{dir}/release");
    let nowhere = format!("{dir}/nowhere");
    assert!(same_path(&toolchain::find_in(&a, &b, &beside), &a));
    // a folder stands for the psxrs-build inside it
    let chosen = toolchain::find_in("", &format!("{dir}/chosen"), &beside);
    assert!(same_path(&chosen, &b));
    assert!(same_path(&toolchain::find_in(&nowhere, "", &beside), &c));
    assert!(toolchain::find_in(&nowhere, &nowhere, &nowhere).is_empty());
}

#[test]
fn status_says_found_runs_and_checks() {
    let (_t, dir) = tmp();
    let limit = Duration::from_secs(10);
    let ok = fake_as(&format!("{dir}/a"), "psxrs-build");
    let s = toolchain::check(&ok, limit);
    assert!(s.found() && s.can_build() && s.problem().is_empty() && s.relinks);
    let status = s.status();
    assert!(status.ends_with("runs; all checks passed"), "{status}");
    // a file that is no program does not run
    let broken = format!("{dir}/c/psxrs-build{EXE}");
    write(&broken, b"not a program");
    let status = toolchain::check(&broken, limit).status();
    assert!(status.contains("does not run"), "{status}");
    // one from before relink: no `relink` in its contract
    let old = fake_as(&format!("{dir}/old"), "psxrs-build");
    write(&format!("{dir}/old/old"), b"");
    assert!(!toolchain::check(&old, limit).relinks);
    if std::env::var("PSXRS_BUILD").is_err() {
        let missing = Toolchain::default();
        assert_eq!(missing.status(), words_build::NOT_FOUND);
        assert_eq!(missing.problem(), words_build::NOT_FOUND);
        assert!(!missing.can_build());
    }
}

#[test]
fn the_choice_is_saved_by_the_flag_and_emptied() {
    let (_t, dir) = tmp();
    let lib = fixture(&dir);
    let exe = fake_as(&format!("{dir}/dev"), "psxrs-build");
    let out = psxrs(
        &format!("{dir}/data"),
        &["--library", &lib, "--psxrs-build", &exe, "--doctor"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let saved = library(&lib)["psxrsBuild"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(same_path(&saved, &exe), "{saved}");
    let mut app = app_with(&dir, vec![]);
    app.lib.path = lib.clone();
    app.open();
    assert!(same_path(&app.lib.psxrs_build, &exe));
    app.set_psxrs_build("");
    assert_eq!(library(&lib)["psxrsBuild"], "");
}

#[test]
fn a_source_is_imported_with_its_card_and_built() {
    let (_t, dir) = tmp();
    let source = format!("{dir}/games/CUSA00001");
    write(&format!("{source}/eboot.bin"), b"\x7FELF");
    write(&format!("{source}/sce_sys/param.json"), b"{}");
    write(&format!("{source}.png"), &png());
    let mut app = app_with(&dir, vec![]);
    app.lib.output_root = format!("{dir}/out");
    assert!(app.import_source(&source, false, ""));
    let g = app.lib.games[0].clone();
    assert!(g.title == "CUSA00001 (fake)" && g.title_id == "CUSA00001");
    #[cfg(not(target_os = "macos"))]
    assert_eq!(g.build_dir, format!("{dir}/out/psxrs/CUSA00001 fake"));
    #[cfg(target_os = "macos")]
    assert_eq!(g.build_dir, format!("{dir}/out/CUSA00001 fake"));
    assert!(!g.cover.is_empty(), "the icon became the card's cover");
    assert!(app.card_of(&g).action == "Build" && app.card_of(&g).action_enabled);
    app.start_build();
    settle(&mut app);
    let g = app.lib.games[0].clone();
    let log = read(&g.build_log());
    assert!(
        log.contains("@progress\tgenerate") && log.contains("@result\tok"),
        "{log}"
    );
    assert!(
        psxrs_launcher::services::build_facts::has_build(&g),
        "{log}"
    );
    assert!(app.facts_of(&g.id).playable());
    assert_eq!(app.card_of(&g).action, "Play");
    // without psxrs-build nothing builds; the built game still plays
    app.tools = Toolchain::default();
    let unbuilt = psxrs_launcher::model::game::Game {
        id: "u".into(),
        ..g.clone()
    };
    app.lib.games.push(unbuilt.clone());
    app.refresh_facts();
    assert!(!app.card_of(&unbuilt).action_enabled || app.facts_of("u").playable());
    assert!(app.card_of(&g).action_enabled);
}
