//! The psxrs front end: a Win32 window, a log file, the ini settings and the capture path.
//!
//! Written new for psxrs (owner decision, docs/01-PLAN.md, 12.5): nxrs's front end is the behavioural
//! reference, not code to carve down — its window and lib are tied to the Switch OS layer psxrs does not
//! have. Kept behaviours: the Win32 window and message loop, DPI handling, title and icon, F11 and
//! Alt+Enter fullscreen, Escape and close, the log file beside the game's data folder.
//!
//! Boundary: everything above `services/platform` talks to the window through the `FrontHost` trait, so
//! nothing here names a console. P1 opens the window with a game's title and icon; input, the control
//! pipe, metrics and capture arrive with later slices (docs/01-PLAN.md).

pub mod constants;
pub mod model;
mod services;

use std::path::Path;

pub use model::{Display, FrontHost};

/// Opens the shell window and runs its message loop until the host accepts a close request.
pub fn run(display: &Display, host: &mut dyn FrontHost) -> Result<(), String> {
    let config_path = display.data_dir.join(constants::window::CONFIG_FILE);
    let log_path = display.data_dir.join(constants::window::LOG_FILE);
    let config = psxrs_config::Config::load(&config_path).map_err(|error| error.to_string())?;
    services::log::append(&log_path, constants::window::LOG_STARTED)?;
    let image = services::icon::decode(&display.icon_png)?;
    let title = window_title(&display.title);
    let final_config = services::platform::run(&title, &image, config, host)?;
    if final_config != config || !config_path.exists() {
        final_config
            .save(&config_path)
            .map_err(|error| error.to_string())?;
    }
    services::log::append(&log_path, constants::window::LOG_CLOSED)
}

/// Formats the window caption without carrying any console-specific words into the front.
pub fn window_title(game_title: &str) -> String {
    format!("{game_title}{}", constants::window::TITLE_SUFFIX)
}

/// Validates icon bytes through the same decoder as the window and reports their dimensions.
pub fn icon_size(icon_png: &[u8]) -> Result<(u32, u32), String> {
    services::icon::decode(icon_png).map(|image| (image.width, image.height))
}

/// Returns the folder beside which config and log files are stored for a source.
pub fn data_dir(source: &Path) -> Result<std::path::PathBuf, String> {
    if source.is_dir() {
        return Ok(source.to_path_buf());
    }
    source
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| constants::window::NO_DATA_DIR.to_string())
}
