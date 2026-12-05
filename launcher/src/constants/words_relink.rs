//! What Relink host says: the game's lifted image linked again with this psxrs-build (`psxrs-build
//! relink`, docs/03 §8), from the objects its last full build kept; nothing is translated.

/// Why it cannot run now (the disabled entry's tooltip, a headless run's error).
pub const NO_BUILD: &str = "No build to relink: build the game first.";
pub const OTHER_BUILD: &str = "Another build is running.";
pub const RUNNING: &str = "The game is running.";
/// Whether its build can be relinked, psxrs-build says when it runs.
pub const CHECKING: &str = "Still checking psxrs-build. Try again in a moment.";
pub const NO_VERB: &str = "This psxrs-build has no relink (it is from before Relink host). Choose \
                           a newer one in File > Settings > Engine, or build the game in full.";
pub const CANNOT_START: &str = "Cannot relink";
pub const OUTPUT: &str = "Relink output";
pub const OUTPUT_COMPLETE: &str = "Relink output — complete";
pub const OUTPUT_STOPPED: &str = "Relink output — stopped";
pub const DONE: &str = "Relink complete. The game now runs on this psxrs-build.";
pub const FAILED: &str = "Relink failed (exit {}). See the build log for details.";
pub const CANCELLED: &str = "Relink cancelled. The game keeps a whole build.";
pub const JOB_DONE: &str = "Relink complete — ready to play";
pub const JOB_STOPPED: &str = "Relink stopped — see output";
