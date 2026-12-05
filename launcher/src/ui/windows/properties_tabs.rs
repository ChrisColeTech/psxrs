//! Properties' General, Build and Artwork sections (`editGame`) in the family's page grammar: Groups
//! of labelled rows, the explanations in the info marks' tooltips.

use crate::constants::{words_library as l, words_settings as w};
use crate::flows::App;
use crate::flows::properties::PropertiesDraft;
use crate::ui::widgets::field::{self, Browse};
use crate::ui::widgets::page::{group, readout, row, rule};
use crate::ui::widgets::rail::Icon;
use egui::Ui;

const NAME_TIP: &str = "The name the library shows. The build keeps its executable name.";
const SOURCE_TIP: &str = "The game's PS4 or PS5 package (.pkg) or its game folder (eboot.bin and \
    sce_sys, or a dump tool's app0, source and sce_sys). The game reads its data from here while \
    it plays.";
const FOLDER_TIP: &str =
    "Where this game's build goes: the player, the lifted program and its package, its settings.";
const EXE_TIP: &str = "The build's file name; it is set when the game is added.";
const WORKERS_TIP: &str =
    "Compiler processes for this game's builds; Use default follows Settings > Build defaults.";
const SETTINGS_TIP: &str = "The player's psxrs.ini (window, frame cap, controls), in the build's \
    <name>_data.host folder; the game writes it the first time it plays.";
const IMAGES: (&str, &[&str]) = ("Images", &["png", "jpg", "jpeg", "webp", "bmp"]);

pub fn general(ui: &mut Ui, app: &App, d: &mut PropertiesDraft) {
    group(ui, Icon::General, "Game", w::PATHS_NOTE);
    row(ui, "Display name", NAME_TIP, |ui| {
        field::text(ui, &mut d.title, "", "Display name");
    });
    ui.add_enabled_ui(!d.locked, |ui| {
        row(ui, "Source", SOURCE_TIP, |ui| {
            ui.vertical(|ui| {
                let filter = Browse::File(Some(l::GAME_FILTER));
                field::path(ui, &mut d.source, "Source", "Choose source", filter, "");
                if crate::ui::widgets::button::ghost(ui, w::CHOOSE_FOLDER, true).clicked()
                    && let Some(folder) =
                        crate::flows::pick("Choose game folder", &d.source, Browse::Folder)
                {
                    d.source = app.native(&folder);
                }
            });
        });
    });
    rule(ui);
    group(ui, Icon::General, "About", w::ABOUT_GAME_NOTE);
    row(ui, "Format", "", |ui| readout(ui, d.game.format()));
    if !d.game.title_id.is_empty() {
        row(ui, "Title ID", "", |ui| readout(ui, &d.game.title_id));
    }
    row(ui, "Status", "", |ui| readout(ui, &d.status));
}

pub fn build(ui: &mut Ui, app: &App, d: &mut PropertiesDraft) {
    group(ui, Icon::Build, "Build", FOLDER_TIP);
    row(ui, "Build folder", FOLDER_TIP, |ui| {
        let pick = "Choose build output folder";
        field::path(
            ui,
            &mut d.build_dir,
            "Build folder",
            pick,
            Browse::Folder,
            "",
        );
    });
    row(ui, "Executable name", EXE_TIP, |ui| {
        if d.adding {
            field::text(ui, &mut d.output_name, "", "Executable name");
        } else {
            field::fixed(ui, &d.output_name, "Executable name");
        }
    });
    row(ui, "Compiler workers", WORKERS_TIP, |ui| {
        let shown = if d.workers == 0 {
            w::USE_DEFAULT.to_string()
        } else {
            d.workers.to_string()
        };
        let value = egui::DragValue::new(&mut d.workers)
            .range(0..=64)
            .speed(0.1);
        ui.add(value.custom_formatter(move |_, _| shown.clone()));
    });
    if !d.adding {
        let ini = d.game.settings_file();
        row(ui, "Settings file", SETTINGS_TIP, |ui| {
            let open = w::OPEN_SETTINGS_FILE;
            if crate::ui::widgets::button::ghost(ui, open, app.exists(&ini)).clicked() {
                app.open_path(&ini);
            }
        });
    }
}

pub fn artwork(ui: &mut Ui, d: &mut PropertiesDraft) {
    group(ui, Icon::Artwork, "Artwork", w::ARTWORK_NOTE);
    row(
        ui,
        "Cover image",
        "The card's picture in the gallery.",
        |ui| {
            let browse = Browse::File(Some(IMAGES));
            field::path(ui, &mut d.cover, "Cover image", "Choose cover", browse, "");
        },
    );
    row(ui, "Background image", w::ARTWORK_NOTE, |ui| {
        let browse = Browse::File(Some(IMAGES));
        let pick = "Choose background artwork";
        field::path(ui, &mut d.background, "Background image", pick, browse, "");
    });
}
