//! Through the real shell: Remove from library's tick box (ticked by default; unticked, Remove keeps
//! the build) in the question box.

mod common;

use common::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use psxrs_launcher::flows::{Action, App};
use psxrs_launcher::model::game::Game;
use psxrs_launcher::services::jobs::noop;
use psxrs_launcher::ui::shell::Shell;
use std::path::Path;

fn harness(app: App) -> Harness<'static, Shell> {
    HarnessBuilder::default()
        .with_size([1280.0, 800.0])
        .build_ui_state(|ui, s: &mut Shell| s.frame(ui), Shell::new(app, noop()))
}

/// Remove from library on a built game; the tick box as found.
fn remove_dialog(dir: &str) -> (Harness<'static, Shell>, Game) {
    let g = built_game(dir);
    let mut app = app_with(dir, vec![g.clone()]);
    app.dispatch(Action::RemoveGame);
    let mut h = harness(app);
    h.run_steps(4);
    (h, g)
}

const TICK: &str = "Also delete the build (1 MB)";

#[test]
fn remove_ticked_by_default_deletes_the_build() {
    let (_t, dir) = tmp();
    let (mut h, g) = remove_dialog(&dir);
    let tick = h.get_by_role_and_label(Role::CheckBox, TICK);
    assert_eq!(tick.accesskit_node().toggled(), Some(Toggled::True));
    // the question is the heading; its one button is the verb (no Yes / No)
    assert!(
        h.query_by_label("Remove “Tetris” from the library?")
            .is_some()
    );
    assert!(h.query_by_label("Yes").is_none() && h.query_by_label("No").is_none());
    h.get_by_label("Remove").click();
    h.run_steps(4);
    assert!(h.state().app.lib.games.is_empty());
    assert!(!Path::new(&g.build_dir).exists(), "the build went");
    assert!(
        Path::new(&g.source).is_file(),
        "the package is never touched"
    );
}

#[test]
fn remove_unticked_keeps_the_build() {
    let (_t, dir) = tmp();
    let (mut h, g) = remove_dialog(&dir);
    h.get_by_role_and_label(Role::CheckBox, TICK).click();
    h.run_steps(2);
    let tick = h.get_by_role_and_label(Role::CheckBox, TICK);
    assert_eq!(tick.accesskit_node().toggled(), Some(Toggled::False));
    h.get_by_label("Remove").click();
    h.run_steps(4);
    assert!(h.state().app.lib.games.is_empty());
    assert!(Path::new(&g.executable()).is_file(), "the build stays");
}
