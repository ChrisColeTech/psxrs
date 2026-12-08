#[cfg(windows)]
mod actions;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
mod closing;
#[cfg(windows)]
mod commands;
#[cfg(windows)]
mod fullscreen;
#[cfg(windows)]
mod help;
#[cfg(windows)]
mod help_events;
#[cfg(windows)]
mod help_geometry;
#[cfg(windows)]
mod help_scroll;
#[cfg(windows)]
mod help_window;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod input_events;
#[cfg(windows)]
mod message_loop;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
pub mod pipe;
#[cfg(not(windows))]
#[path = "pipe_unix.rs"]
pub mod pipe;
#[cfg(windows)]
mod presses;
#[cfg(windows)]
pub mod process;
#[cfg(not(windows))]
#[path = "process_unix.rs"]
pub mod process;
#[cfg(windows)]
mod screenshot;
#[cfg(windows)]
mod sizing;
#[cfg(windows)]
mod test_window;
#[cfg(windows)]
mod title;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use process::prepare_test_run;
#[cfg(windows)]
pub use window::run;

#[cfg(not(windows))]
pub fn prepare_test_run() -> Result<(), String> {
    Err(crate::constants::test_run::NOT_WINDOWS.to_string())
}

/// What the window shows: its caption, the icon, and the details line under the icon.
pub struct Shown<'a> {
    pub title: &'a str,
    pub image: &'a super::icon::Image,
    pub details: &'a str,
}

#[cfg(not(windows))]
pub fn run(
    shown: &Shown<'_>,
    _config: config::Config,
    _host: &mut dyn crate::model::FrontHost,
    _session: &mut crate::services::session::Session,
) -> Result<config::Config, String> {
    // The run refuses here; `shown` (the caption, icon and details line) is what the macOS
    // window backend (docs/13 §4.4, M3) will draw once it exists.
    let _ = (shown.title, shown.image, shown.details);
    Err("the psxrs shell window requires Windows".to_string())
}
