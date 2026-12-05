//! What the selected game's commands can do now (`refreshSelection`): the menus, the context menu
//! and the toolbar read these.

use crate::constants::menus as m;
use crate::flows::App;

pub struct Enabled {
    /// Play: its build is there and it is neither running nor building
    pub play: bool,
    /// Build: psxrs-build was found, its source is there and no build runs
    pub build: bool,
    pub stop: bool,
    pub stop_label: &'static str,
    pub exists: bool,
    pub remove: bool,
    pub save_folder: bool,
    pub log: bool,
}

pub fn enabled(app: &App) -> Enabled {
    let id = app.selected_id();
    let f = id.as_deref().map(|i| app.facts_of(i)).unwrap_or_default();
    let (playing, building) = id
        .as_deref()
        .map_or((false, false), |i| (app.is_running(i), app.is_building(i)));
    let exists = id.is_some();
    let idle = exists && !app.demo && !playing && !building;
    Enabled {
        play: idle && f.playable(),
        build: idle && !app.builder_busy() && f.source_available && app.build_problem().is_empty(),
        stop: building || playing,
        stop_label: if building { m::CANCEL_BUILD } else { m::STOP },
        exists,
        remove: exists && !playing && !building,
        save_folder: exists && app.has_saves(),
        log: app.has_log(),
    }
}
