//! Intervals and limits, in milliseconds unless said.

/// Running games are looked for this often.
pub const POLL_MS: u64 = 2500;
/// `psxrs-build doctor` (Settings > Engine's psxrs-build status) may take this long.
pub const PSXRS_CHECK_MS: u64 = 10_000;
/// `psxrs-build contract` (whether it can relink), asked after its doctor answered: it only
/// prints, so one that takes longer has no such verb.
pub const PSXRS_CONTRACT_MS: u64 = 3_000;
/// `psxrs-build info --icon` (a psxrs source's card at import) may take this long.
pub const PSXRS_INFO_MS: u64 = 20_000;
/// Linux: SIGKILL follows SIGTERM after this.
pub const KILL_GRACE_MS: u64 = 4000;
/// After the child exits, its pipe is drained for at most this long (a grandchild may hold it).
pub const DRAIN_MS: u64 = 3000;
/// Engine events handled per frame at most (a burst of lines never stalls a frame).
pub const EVENTS_PER_FRAME: usize = 400;
/// `--screenshot` waits this long by default; `--show-menu` opens the menu after this.
pub const SCREENSHOT_DELAY_MS: u64 = 1100;
pub const SHOW_MENU_MS: u64 = 300;
/// `--record` saves up to this many frames a second (no more than the window draws: about two in
/// a disconnected remote session), and lists them with their unix times in this file.
pub const RECORD_FPS: f64 = 12.0;
pub const RECORD_TIMES: &str = "frames.times";
/// At exit the frames still queued get this long to be written.
pub const RECORD_DRAIN_MS: u64 = 5000;
/// A headless verb waits for its run this long at most.
pub const HEADLESS_LIMIT_S: u64 = 6 * 60 * 60;
