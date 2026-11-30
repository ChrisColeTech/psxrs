//! A built game's player (docs/03): what it runs, where it writes, and what its window says.

/// The run goes past the startup boundary to the game's first stop (lift-run reads this).
pub const CONTINUE_ENV: &str = "PSXRS_X5_CONTINUE";
/// The lift run's own output, beside the window's run.log.
pub const RUN_LOG: &str = "lift-run.log";
pub const MANIFEST: &str = "manifest.json";
/// A player `<name>.exe` plays the package in `<name>_data` beside it (nxrs's build layout).
pub const DATA_SUFFIX: &str = "_data";
/// How often the player looks at its run.
pub const POLL_MS: u64 = 100;
/// The line lift-run's error starts with, and the stop it names.
pub const ERROR_PREFIX: &str = "psxrs-build: ";
pub const STOPPED_AT: &str = "lift guest stopped at ";
pub const UNIMPLEMENTED: &str = "Unimplemented ";
/// Where every psxrs title stops today: the GPU slice (X6) has not landed.
pub const GPU_BOUNDARY: &str = "sceVideoOutOpen";

pub const RUNNING: &str = "Running the game (lift backend)…";
pub const STOP_GPU: &str = "Stopped at sceVideoOutOpen: the game asked to open its video output, \
                            and psxrs has no graphics yet (the GPU slice, X6). This is where \
                            psxrs ends today; it is not a crash.";
pub const STOP_UNIMPLEMENTED: &str = "Stopped at {}: psxrs does not implement it yet.";
pub const STOP_OTHER: &str = "Stopped: {}";
pub const ENDED: &str = "The run ended without a stop.";
pub const NOT_STARTED: &str = "The run did not start: {}";
pub const DETAILS: &str = "The run's output is in lift-run.log beside the game.";
