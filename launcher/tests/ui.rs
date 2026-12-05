//! The window by its accessible names: the menus (only what psxrs can do), the filters popover and
//! Escape, Properties' sections, Build and Play acting at once, the blue accent.

mod common;

use common::*;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};
use psxrs_launcher::constants::{menus, theme as tokens};
use psxrs_launcher::flows::surface::Surface;
use psxrs_launcher::flows::view_state::Filters;
use psxrs_launcher::flows::{Action, App, Outcome};
use psxrs_launcher::services::jobs::noop;
use psxrs_launcher::ui::chrome::menu_model::{self, Item};
use psxrs_launcher::ui::shell::Shell;
use psxrs_launcher::ui::theme;

fn harness(app: App) -> Harness<'static, Shell> {
    let shell = Shell::new(app, noop());
    HarnessBuilder::default()
        .with_size([1280.0, 800.0])
        .build_ui_state(|ui, s: &mut Shell| s.frame(ui), shell)
}

fn labels(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|i| {
            if let Item::Command { label, .. } = i {
                label.clone()
            } else {
                "-".into()
            }
        })
        .collect()
}

#[test]
fn the_menus_hold_only_what_psxrs_does() {
    let (_t, dir) = tmp();
    let mut app = App::new(&format!("{dir}/library.json"), true, noop());
    app.open();
    assert_eq!(menus::MENUS, ["File", "Game", "View", "Help"]);
    let want = ["Add game", "Add game folder…", "-", "Settings", "-", "Exit"];
    assert_eq!(labels(&menu_model::menu(&app, "File")), want);
    let want = ["Play", "Stop", "Build", "-", "Remove from library…"];
    assert_eq!(labels(&menu_model::menu(&app, "Game")), want);
    assert_eq!(labels(&menu_model::menu(&app, "Help")), ["About psxrs"]);
    let everything: Vec<String> = menus::MENUS
        .iter()
        .flat_map(|m| labels(&menu_model::menu(&app, m)))
        .chain(labels(&menu_model::context(&app)))
        .collect();
    for gone in ["DLC", "Update", "keys", "Import", "Web", "web", "nxrs"] {
        assert!(!everything.iter().any(|l| l.contains(gone)), "{gone}");
    }
    let mut h = harness(app);
    h.run();
    h.get_by_label("Game").click();
    h.run();
    assert!(
        h.query_by_label("Remove from library…").is_some(),
        "the menu opened"
    );
    assert!(
        !std::path::Path::new(&format!("{dir}/library.json")).exists(),
        "the demo saves nothing"
    );
}

#[test]
fn filters_clear_as_one_change_and_escape_closes() {
    let mut f = Filters {
        search: "Tetris".into(),
        state: 2,
        source: 1,
        sort: Some(2),
        ..Filters::default()
    };
    f.clear();
    assert_eq!(
        (f.search.as_str(), f.state, f.source, f.sort),
        ("", 0, 0, Some(0))
    );
    let (_t, dir) = tmp();
    let app = app_with(&dir, vec![built_game(&dir)]);
    let mut h = harness(app);
    h.run();
    h.get_by_label("Search & Filter").click();
    h.run();
    assert!(h.query_by_label("Search game titles").is_some());
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().app.filters.open);
}

#[test]
fn properties_has_general_build_and_artwork() {
    let (_t, dir) = tmp();
    let mut app = app_with(&dir, vec![built_game(&dir)]);
    app.dispatch(Action::Properties(0));
    let mut h = harness(app);
    h.run();
    for section in ["General", "Build", "Artwork"] {
        assert!(h.query_by_label(section).is_some(), "{section}");
    }
    for gone in ["Runtime", "DLC", "Updates"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
    assert!(h.query_by_label("CUSA00001").is_some(), "the title ID");
    // no Cancel in the footer: the header's X discards the Draft
    assert!(h.query_by_label("Cancel").is_none());
    h.get_by_label("Close Tetris — Properties").click();
    h.run();
    assert!(h.state().app.surfaces.is_empty());
}

/// Build and Play act at once: no Native-or-Web question.
#[test]
fn build_and_play_act_without_a_question() {
    let (_t, dir) = tmp();
    let mut g = built_game(&dir);
    g.built_source.clear();
    let mut app = app_with(&dir, vec![g]);
    app.dispatch(Action::Build);
    assert!(app.is_building("g") && app.surfaces.is_empty());
    settle(&mut app);
    assert_eq!(
        app.outcomes,
        [Outcome::Smoke(true)],
        "{:?}",
        app.console.lines
    );
    assert!(app.facts_of("g").playable());
    let card = app.card_of(&app.lib.games[0].clone());
    assert!(card.action == "Play" && card.action_enabled);
    assert!(
        !app.surfaces
            .iter()
            .any(|s| matches!(s, Surface::Question { .. }))
    );
}

#[test]
fn the_accent_is_blue_by_default_and_others_stay() {
    assert_eq!(tokens::DEFAULT_ACCENT, "blue");
    assert_eq!(theme::palette("dark", "blue").accent, theme::hex("#6fa8ff"));
    assert_eq!(
        theme::palette("light", "blue").accent,
        theme::hex("#1f5fbf")
    );
    // an unknown accent is the default
    assert_eq!(
        theme::palette("light", "nonsense").accent,
        theme::hex("#1f5fbf")
    );
    assert_eq!(theme::palette("dark", "lime").accent, theme::hex("#b5f36b"));
    assert_eq!(
        theme::palette("light", "rose").accent,
        theme::hex("#ab2456")
    );
    let (_t, dir) = tmp();
    let app = App::new(&format!("{dir}/library.json"), false, noop());
    assert_eq!(app.appearance.1, "blue");
    assert_eq!(app.lib.accent_color, "blue");
}

/// The accent text keeps WCAG AA contrast (4.5:1) on every accent, in both modes.
#[test]
fn accent_text_reads_on_every_accent() {
    let luminance = |c: egui::Color32| {
        let lin = |v: u8| {
            let s = f64::from(v) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    };
    for mode in ["dark", "light"] {
        for (id, ..) in tokens::ACCENTS {
            let p = theme::palette(mode, id);
            let (a, b) = (luminance(p.accent), luminance(p.accent_text));
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(ratio >= 4.5, "{mode} {id}: {ratio:.2}");
        }
    }
}
