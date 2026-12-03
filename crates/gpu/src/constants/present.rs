//! Host presentation policy, not guest timing or vblank emulation.
pub const WAIT_NS: u64 = 5_000_000_000;
pub const ACQUIRE_NS: u64 = 1_000_000_000;
pub const MAINTENANCE_REQUIRED: &str =
    "window presentation requires VK_EXT_swapchain_maintenance1 and swapchainMaintenance1";
pub const SURFACE_REQUIRED: &str =
    "window presentation requires VK_EXT_surface_maintenance1 and its instance dependencies";
pub const CLOSED: &str = "presentation is closed";
pub const FAILED: &str = "presentation stopped after an earlier failure";
pub const RETIRE_FATAL: &str = "fatal: cannot prove presentation retirement; terminating process";
pub const RENDER_UNCONFIRMED: &str = "present render submission has no completion proof";
pub const RENDER_FATAL: &str =
    "fatal: unconfirmed present render ownership; retaining all owners until process termination";
pub const LOCK_POISONED: &str = "the presentation close gate lock is poisoned";
