/// A test run's folder holds this file, locked while a run uses the folder.
pub const MARKER: &str = "psxrs-test-run.txt";
pub const MARKER_TEXT: &str = "A psxrs test run's folder: its settings, logs, saves and data.\n";
/// The lift run's own output.
pub const RUN_LOG: &str = "lift-run.log";
pub const CAPTURES: &str = "captures";
pub const SAVES: &str = "savedata";
/// Where the title's `/data`, `/temp` and `/temp0` are.
pub const STORAGE: [&str; 2] = ["data", "temp"];

pub const REFUSED: &str = "test run refused";
pub const NOT_ABSOLUTE: &str = "the folder must be a full path";
pub const SHARED: &str = "the folder is, or holds, a place other runs use";
pub const INSIDE_SHARED: &str = "the folder is inside a place other runs use";
pub const NOT_ITS_OWN: &str =
    "the folder has files in it and is not a test run's (it has no psxrs-test-run.txt)";
pub const IN_USE: &str = "another test run is using the folder";
/// How long to wait for the marker's lock before saying the folder is in use: `flock` locks
/// are inherited by a forked child of another run until it execs, so a refusal can be transient.
pub const LOCK_TRIES: u32 = 100;
pub const LOCK_WAIT_MS: u64 = 2;
pub const OUTSIDE: &str = "outside the test run's folder";
pub const BROKEN_LINK: &str = "a link that cannot be followed";
pub const NO_CONSOLE: &str = "the program has no console for the game's process to share, so \
     Windows would open a window for one (start it with CREATE_NO_WINDOW, or from a console)";
pub const NOT_WINDOWS: &str = "a test run needs Windows";

pub const FOCUS_REFUSED: &str = "error: focus is refused in a test run\n";
pub const AUDIO_SILENT: &str = "audio is silent: this is a test run, so no audio device is opened";
pub const AUDIO_ON: &str = "audio is ON: --sound was given, so the owner can hear this run";
pub const INPUT: &str = "test run: only the control pipe's input reaches the game; no controller \
     is opened, and the keyboard and mouse do nothing";
pub const WINDOW: &str = "test run: a normal window, shown without taking the focus; it can be \
     moved, minimised and clicked like any window, but its keys and mouse do nothing in the game \
     and no controller is opened. Its close button, Alt+F4 and the pipe's quit close it";
