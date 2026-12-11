pub const CLASS_NAME: &str = "psxrs_window";
pub const TITLE_SUFFIX: &str = " - psxrs";
pub const CONFIG_FILE: &str = "psxrs.ini";
pub const LOG_FILE: &str = "run.log";
/// A folder source's host data lives in a sibling folder with this suffix, never inside the
/// source itself (docs/13 §4.4). The player's built package uses the same suffix (build's
/// `HOST_DATA_SUFFIX`), so the two host-data folders never collide with a source.
pub const HOST_SUFFIX: &str = ".host";
pub const LOG_STARTED: &str = "psxrs shell started";
pub const LOG_CLOSED: &str = "psxrs shell closed";
pub const NO_DATA_DIR: &str = "source has no data/output directory";
pub const INVALID_ICON: &str = "icon0.png is not a supported RGBA/RGB PNG";
pub const WINDOW_ERROR: &str = "Win32 window operation failed";
pub const CLOSE_SECONDS: u64 = 20;
pub const CLOSE_ORDER: &str = "close-order";
pub const CLOSE_FAILED: &str = "fatal: presentation could not detach before window destruction";
pub const CLOSE_TIMEOUT: &str = "presentation close exceeded its 20-second deadline";
