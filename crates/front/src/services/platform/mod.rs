#[cfg(windows)]
mod actions;
#[cfg(target_os = "macos")]
#[path = "macos/actions.rs"]
mod actions;
#[cfg(target_os = "macos")]
#[path = "macos/adapter.rs"]
mod adapter;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
pub mod capture;
#[cfg(target_os = "macos")]
#[path = "macos/capture.rs"]
pub mod capture;
#[cfg(windows)]
mod choice;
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
#[cfg(target_os = "macos")]
#[path = "macos/icon.rs"]
mod icon;
#[cfg(windows)]
mod input_events;
#[cfg(windows)]
mod message_loop;
#[cfg(target_os = "macos")]
#[path = "macos/message_loop.rs"]
mod message_loop;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
pub mod pipe;
#[cfg(all(not(windows), not(target_os = "macos")))]
#[path = "pipe_unix.rs"]
pub mod pipe;
#[cfg(target_os = "macos")]
#[path = "pipe_macos.rs"]
pub mod pipe;
#[cfg(windows)]
mod presses;
#[cfg(target_os = "macos")]
#[path = "macos/presses.rs"]
mod presses;
#[cfg(windows)]
pub mod process;
#[cfg(all(not(windows), not(target_os = "macos")))]
#[path = "process_unix.rs"]
pub mod process;
#[cfg(target_os = "macos")]
#[path = "process_macos.rs"]
pub mod process;
#[cfg(windows)]
mod screenshot;
#[cfg(windows)]
mod sizing;
#[cfg(target_os = "macos")]
#[path = "macos/sizing.rs"]
mod sizing;
#[cfg(windows)]
mod test_window;
#[cfg(windows)]
mod title;
#[cfg(target_os = "macos")]
#[path = "macos/title.rs"]
mod title;
#[cfg(windows)]
mod window;
#[cfg(target_os = "macos")]
#[path = "macos/window.rs"]
mod window;

#[cfg(any(windows, target_os = "macos"))]
pub use process::prepare_test_run;
#[cfg(any(windows, target_os = "macos"))]
pub use window::run;

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn prepare_test_run() -> Result<(), String> {
    Err(crate::constants::test_run::NOT_WINDOWS.to_string())
}

/// What the window shows: its caption, the icon, and the details line under the icon.
pub struct Shown<'a> {
    pub title: &'a str,
    pub image: &'a super::icon::Image,
    pub details: &'a str,
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn run(
    shown: &Shown<'_>,
    _config: config::Config,
    _host: &mut dyn crate::model::FrontHost,
    _session: &mut crate::services::session::Session,
) -> Result<config::Config, String> {
    // The run refuses here; `shown` (the caption, icon and details line) is what a window
    // backend (Win32 or AppKit, docs/13 §4.4) would draw. Only Windows and macOS have one.
    let _ = (shown.title, shown.image, shown.details);
    Err("the psxrs shell window requires Windows or macOS".to_string())
}
