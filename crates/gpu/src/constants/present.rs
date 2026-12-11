//! Host presentation policy, not guest timing or vblank emulation.
pub const WAIT_NS: u64 = 5_000_000_000;
pub const ACQUIRE_NS: u64 = 1_000_000_000;
/// How long a capture of the last frame waits for a submission that holds the presenter; then
/// it has none, and the window's thread (which answers the control socket too) goes on.
pub const CAPTURE_PATIENCE: std::time::Duration = std::time::Duration::from_secs(3);
pub const MAINTENANCE_REQUIRED: &str =
    "window presentation requires VK_EXT_swapchain_maintenance1 and swapchainMaintenance1";
pub const SURFACE_REQUIRED: &str =
    "window presentation requires VK_EXT_surface_maintenance1 and its instance dependencies";
/// Only the Win32 and Metal surface paths exist; a host with neither refuses by name here.
#[cfg(not(any(windows, target_os = "macos")))]
pub const HOST_SURFACE_MISSING: &str =
    "no window surface on this host: only the Windows Win32 and macOS Metal surfaces exist";
pub const CLOSED: &str = "presentation is closed";
pub const FAILED: &str = "presentation stopped after an earlier failure";
pub const RETIRE_FATAL: &str = "fatal: cannot prove presentation retirement; terminating process";
pub const CLOSE_ORDER: &str = "close-order";
pub const LOCK_POISONED: &str = "the presentation close gate lock is poisoned";
