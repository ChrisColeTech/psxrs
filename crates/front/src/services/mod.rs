// The capture/control/diagnostics/output/reply/panel helpers serve the Windows window and control
// pipe; their macOS counterparts arrive with the AppKit window and Unix socket (docs/13 §4.4, M3).
#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
pub mod control;
#[cfg(windows)]
pub mod diagnostics;
pub mod icon;
pub mod log;
pub mod metrics;
#[cfg(windows)]
pub mod output;
#[cfg(windows)]
pub mod panel_layout;
pub mod platform;
#[cfg(windows)]
pub mod reply;
pub mod session;
pub mod test_run;
