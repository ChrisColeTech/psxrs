//! Properties / Add game: the rail and its section (the family's work window), the footer (Apply or
//! Add game). A Draft: nothing changes until Apply; the X and Escape discard it.

use super::{Reply, properties_tabs};
use crate::constants::words_settings as w;
use crate::flows::App;
use crate::flows::properties::PropertiesDraft;
use crate::ui::popups::authored;
use crate::ui::theme;
use crate::ui::widgets::rail::Icon;
use egui::Ui;

/// The sections down the rail, in the order of `words_settings::PROPERTIES_TABS`.
const ICONS: [Icon; 3] = [Icon::General, Icon::Build, Icon::Artwork];

pub fn show(ui: &mut Ui, app: &mut App, d: &mut PropertiesDraft) -> Reply {
    let p = theme::of(ui.ctx());
    let entries: Vec<(&str, Icon)> = w::PROPERTIES_TABS.iter().copied().zip(ICONS).collect();
    let mut tab = d.tab.min(entries.len() - 1);
    super::rail_window::show(ui, "properties", &entries, &mut tab, |ui, tab| match tab {
        0 => properties_tabs::general(ui, app, d),
        1 => {
            ui.add_enabled_ui(!d.locked, |ui| properties_tabs::build(ui, app, d));
        }
        _ => properties_tabs::artwork(ui, d),
    });
    d.tab = tab;
    let primary = if d.adding { w::ADD_TITLE } else { w::APPLY };
    let mut reply = Reply::default();
    if authored::footer(ui, &p, primary, true) {
        reply.close = app.apply_properties(d);
    }
    reply
}
