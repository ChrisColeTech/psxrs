// The capture/control/diagnostics/output/reply helpers serve the window and control endpoint on
// every host with one; they are portable (docs/13 §4.4). `panel_layout` drives only the Win32
// text painting.
#[cfg(any(windows, target_os = "macos"))]
pub mod capture;
#[cfg(any(windows, target_os = "macos"))]
pub mod control;
#[cfg(any(windows, target_os = "macos"))]
pub mod diagnostics;
pub mod icon;
pub mod log;
pub mod metrics;
#[cfg(any(windows, target_os = "macos"))]
pub mod output;
#[cfg(windows)]
pub mod panel_layout;
pub mod platform;
#[cfg(any(windows, target_os = "macos"))]
pub mod reply;
pub mod session;
pub mod test_run;
