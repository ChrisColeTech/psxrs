//! What a build says.

pub const BUSY: &str = "Another build is already running.";
pub const NO_FOLDER: &str = "Cannot create the build output folder.";
pub const NOT_STARTED: &str = "psxrs-build did not start: ";
pub const CANCELLED: &str = "Build cancelled. Saves were not touched. Build again before playing.";
pub const FAILED: &str = "Build failed (exit {}). See the build log for details.";
pub const MISSING_FILES: &str =
    "psxrs-build exited successfully but the expected build files are missing.";
pub const DONE: &str = "Build complete. Your game is ready to play.";
pub const CANNOT_START: &str = "Cannot start build";
pub const LOG_HEADER: &str = "psxrs build · ";
pub const OUTPUT: &str = "Build output";
pub const OUTPUT_COMPLETE: &str = "Build output — complete";
pub const OUTPUT_STOPPED: &str = "Build output — stopped";
pub const JOB_COMPLETE: &str = "Build complete — ready to play";
pub const JOB_STOPPED: &str = "Build stopped — see output";
pub const PLACEHOLDER: &str = "Build output appears here. Select a game and choose Build to begin.";
pub const CLOSE_TITLE: &str = "Build in progress";
pub const CLOSE_TEXT: &str = "Cancel the build and close the launcher?";
pub const CLOSE_VERB: &str = "Stop build and close";

/// psxrs-build's problems and its doctor.
pub const NOT_FOUND: &str = "psxrs-build was not found. It ships beside psxrs.exe; for a \
    development build choose it in File > Settings > Engine (or set PSXRS_BUILD).";
pub const PROBLEM_PREFIX: &str = "psxrs engine: ";
pub const DOCTOR_NONE: &str =
    "psxrs-build doctor printed no checks (a psxrs-build from before its launcher contract?)";
pub const DOCTOR_CHECKING: &str = "Checking…";
pub const DOCTOR_NO_ENGINE: &str = "psxrs-build not found: no checks.";
pub const DOCTOR_PASSED: &str = "All checks passed.";
pub const DOCTOR_FAILED: &str = "{} check(s) failed.";
pub const BADGE_READY: &str = "Engine ready";
pub const BADGE_PROBLEM: &str = "Setup needed";
pub const BADGE_CHECKING: &str = "Checking…";
pub const POPUP_READY: &str = "Build tools";
pub const POPUP_PROBLEM: &str = "Build setup problem";
pub const OPEN_SETTINGS: &str = "Open Settings";
pub const MISSING: &str = "Missing";
