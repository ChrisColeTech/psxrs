//! The psxrs front end: a Win32 window, a log file, the ini settings and the capture path.
//!
//! Written new for psxrs (owner decision, docs/01-PLAN.md, 12.5): nxrs's front end is the behavioural
//! reference, not code to carve down — its window and lib are tied to the Switch OS layer psxrs does not
//! have. Kept behaviours: the Win32 window and message loop, DPI handling, title and icon, F11 and
//! Alt+Enter fullscreen, Escape and close, the log file beside the game's data folder.
//!
//! Boundary: everything above `services/platform` talks to the window through the `FrontHost` trait, so
//! nothing here names a console. P1 carries the operational shell: input, control pipe, metrics,
//! capture, help, logging and graceful close.

pub mod constants;
pub mod model;
mod services;

use std::path::Path;
use std::sync::Arc;

pub use model::{Display, FrontHost};
pub use services::platform::prepare_test_run;
pub use services::test_run::{Shared, TestRun};

/// Opens the shell window and runs its message loop until the host accepts a close request.
pub fn run(display: &Display, host: &mut dyn FrontHost) -> Result<(), String> {
    run_with(display, host, None)
}

/// `run`, or a test run in its own folder: nothing but the control pipe reaches the host, the
/// window never takes the focus or comes to the front, and nothing is written elsewhere.
pub fn run_with(
    display: &Display,
    host: &mut dyn FrontHost,
    test: Option<Arc<TestRun>>,
) -> Result<(), String> {
    let config_path = match &test {
        Some(test) => test.settings(),
        None => display.data_dir.join(constants::window::CONFIG_FILE),
    };
    if test.is_none()
        && display.backend == "lift"
        && let Some(parent) = display.data_dir.parent()
    {
        config::inherit(&config_path, &parent.join(constants::window::CONFIG_FILE))
            .map_err(|error| error.to_string())?;
    }
    let mut config = config::Config::load(&config_path).map_err(|error| error.to_string())?;
    config.fullscreen &= test.is_none();
    let (folder, backend) = (&display.data_dir, &display.backend);
    let mut session = services::session::Session::start(folder, config, backend, test)?;
    session.config_path = config_path.clone();
    let controls = config::Controls::load(&config_path).map_err(|error| error.to_string())?;
    session.configure_controls(&controls);
    let image = services::icon::decode(&display.icon_png)?;
    let title = window_title(&display.title);
    let shown = services::platform::Shown {
        title: &title,
        image: &image,
        details: &display.details,
    };
    let final_config = services::platform::run(&shown, config, host, &mut session)?;
    session
        .status
        .closing
        .store(true, std::sync::atomic::Ordering::Release);
    session.metrics.tick(&session.status);
    session.logger.line(constants::window::LOG_CLOSED);
    if final_config != config || !config_path.exists() {
        final_config
            .save(&config_path)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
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
