//! What the flags do to a freshly opened window or headless run, in order: psxrs-build, select,
//! appearance preview, the views and windows to open.

use super::Options;
use crate::flows::{Action, App};

/// Before anything runs.
pub fn apply(app: &mut App, o: &Options) {
    if let Some(path) = &o.psxrs_build {
        app.set_psxrs_build(path);
    }
    if let Some(title) = &o.select_title {
        app.select_title(title);
    }
    if o.preview_theme.is_some() || o.preview_accent.is_some() {
        let mode = o.preview_theme.clone().unwrap_or_else(|| "dark".into());
        app.appearance = (
            mode,
            o.preview_accent
                .clone()
                .unwrap_or_else(|| crate::constants::theme::DEFAULT_ACCENT.into()),
        );
    }
    if o.list_view {
        app.lib.view_mode = 1;
    }
    if o.show_console {
        app.lib.console.visible = true;
    }
}

/// The windows the flags open (after the window is up).
pub fn windows(app: &mut App, o: &Options) {
    let opens = [
        (o.show_properties, Action::Properties(o.properties_tab)),
        (o.show_appearance, Action::Settings(2)),
        (o.show_engine_settings, Action::Settings(0)),
    ];
    for (wanted, action) in opens {
        if wanted {
            app.dispatch(action);
        }
    }
    let named = match o.show_window.as_deref() {
        Some("remove") => Some(Action::RemoveGame),
        Some("about") => Some(Action::About),
        Some("build-settings") => Some(Action::Settings(1)),
        Some("tool") => Some(Action::ToolPopup),
        Some("close-build") => {
            app.ask_close();
            None
        }
        _ => None,
    };
    named.into_iter().for_each(|a| app.dispatch(a));
    if let Some(source) = &o.show_add {
        app.import_source(source, true, "");
    }
    if o.show_filters {
        app.filters.open = true;
        app.filters.focus_search = true;
    }
}
