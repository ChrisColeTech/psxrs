//! Settings' sections (`showSettings`) in the family's page grammar: each a Group or two of labelled
//! rows, the explanations in the info marks' tooltips.

use crate::constants::{engine as e, theme as tokens, words_settings as w};
use crate::flows::App;
use crate::flows::settings::SettingsDraft;
use crate::model::path_text::display;
use crate::ui::theme;
use crate::ui::widgets::field::{self, Browse};
use crate::ui::widgets::page::{group, readout, row, rule};
use crate::ui::widgets::rail::Icon;
use crate::ui::widgets::select;
use egui::{CornerRadius, Sense, Ui, vec2};

pub fn engine(ui: &mut Ui, app: &mut App, s: &mut SettingsDraft) {
    let exe: (&str, &[&str]) = (
        e::PSXRS_BUILD_NAME,
        if cfg!(windows) { &["exe"] } else { &["*"] },
    );
    group(ui, Icon::Engine, w::ENGINE_ROW, w::PSXRS_TIP);
    row(ui, w::PSXRS_ROW, w::PSXRS_TIP, |ui| {
        let browse = Browse::File(Some(exe));
        let (pick, hint) = (w::PSXRS_PICK, w::PSXRS_PLACEHOLDER);
        field::path(ui, &mut s.psxrs_build, w::PSXRS_ROW, pick, browse, hint);
    });
    row(ui, "Status", "", |ui| readout(ui, &app.health_text()));
    rule(ui);
    group(ui, Icon::Engine, w::CHECKS_ROW, w::CHECKS_TIP);
    readout(ui, &app.doctor_text());
    ui.add_space(8.0);
    let can = app.tools_checked && !app.working();
    if crate::ui::widgets::button::ghost(ui, w::CHECK_AGAIN, can).clicked() {
        app.refresh_tools();
    }
}

pub fn builds(ui: &mut Ui, s: &mut SettingsDraft) {
    group(
        ui,
        Icon::Build,
        "Build defaults",
        "Where new builds go and how hard a build works.",
    );
    row(ui, "Build location", w::OUTPUT_PLACEHOLDER, |ui| {
        let browse = Browse::Folder;
        let pick = "Choose default output folder";
        field::path(
            ui,
            &mut s.output_root,
            "Build location",
            pick,
            browse,
            w::OUTPUT_PLACEHOLDER,
        );
    });
    row(ui, w::WORKERS_ROW, w::WORKERS_TIP, |ui| {
        let workers = ui.add(egui::DragValue::new(&mut s.jobs).range(1..=64).speed(0.1));
        let name = w::WORKERS_ROW;
        workers.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
    });
}

pub fn appearance(ui: &mut Ui, app: &mut App, s: &mut SettingsDraft) {
    let mut changed = false;
    let modes = select::words(&[("Dark", "dark".to_string()), ("Light", "light".to_string())]);
    group(
        ui,
        Icon::Appearance,
        "Appearance",
        "The launcher's colors; they preview live.",
    );
    row(ui, "Color mode", "", |ui| {
        changed |= select::select(ui, "Color mode", &mut s.color_mode, &modes)
    });
    row(ui, "Accent color", "", |ui| changed |= accent(ui, s));
    row(ui, "Background", w::BACKGROUND_TIP, |ui| {
        ui.checkbox(&mut s.show_background, w::BACKDROP);
    });
    rule(ui);
    group(ui, Icon::Appearance, "Library", w::LIBRARY_NOTE);
    row(ui, "Library file", "", |ui| {
        readout(ui, &display(&app.lib.path))
    });
    if changed {
        // a live preview; Cancel restores the saved one
        app.appearance = (s.color_mode.clone(), s.accent.clone());
    }
}

/// The accent picker: each choice with its swatch. True when it changed.
fn accent(ui: &mut Ui, s: &mut SettingsDraft) -> bool {
    let before = s.accent.clone();
    let shown = tokens::ACCENTS
        .iter()
        .find(|a| a.0 == s.accent)
        .map_or(tokens::ACCENTS[0].1, |a| a.1);
    let width = ui.available_width();
    egui::ComboBox::from_id_salt("Accent color")
        .selected_text(shown)
        .width(width)
        .show_ui(ui, |ui| {
            for (id, label, ..) in tokens::ACCENTS {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    let fill = theme::palette(&s.color_mode, id).accent;
                    ui.painter().rect_filled(r, CornerRadius::ZERO, fill);
                    ui.selectable_value(&mut s.accent, id.to_string(), label);
                });
            }
        });
    before != s.accent
}
