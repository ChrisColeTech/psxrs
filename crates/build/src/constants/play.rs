//! A built game's player (docs/03): what it runs, where it writes, and what its window says.

/// The run goes past the startup boundary to the game's first stop (lift-run reads this).
pub const CONTINUE_ENV: &str = "PSXRS_X5_CONTINUE";
/// A folder lift-run writes the run's first flips to, as PNG files.
pub const FRAME_DUMP_ENV: &str = "PSXRS_X6_FRAME_DUMP";
/// A folder lift-run writes every submitted draw command buffer's bytes to, before it runs.
pub const SUBMIT_DUMP_ENV: &str = "PSXRS_X6_SUBMIT_DUMP";
/// `play` and `lift-run`: no audio device is opened.
pub const SILENT_AUDIO: &str = "--silent-audio";
/// What such a run prints on stderr before the game's process starts; run scripts look for it.
pub const AUDIO_IS_SILENT: &str = "audio is silent: --silent-audio was given, so no audio device \
     is opened; buffers are taken at the rate a device would play them";
/// The lift run's own output, beside the window's run.log.
pub const RUN_LOG: &str = "lift-run.log";
pub const MANIFEST: &str = "manifest.json";
/// A player `<name>.exe` plays the package in `<name>_data` beside it (nxrs's build layout).
pub const DATA_SUFFIX: &str = "_data";
/// The line the run's error starts with, and the stop it names.
pub const ERROR_PREFIX: &str = "psxrs-build: ";
pub const STOPPED_AT: &str = "lift guest stopped at ";
pub const UNIMPLEMENTED: &str = "Unimplemented ";

pub const RUNNING: &str = "Running the game (lift backend)…";
pub const STOP_UNIMPLEMENTED: &str = "Stopped at {}: psxrs does not implement it yet.";
pub const STOP_OTHER: &str = "Stopped: {}";
pub const ENDED: &str = "The run ended without a stop.";
pub const NOT_STARTED: &str = "The run did not start: {}";
pub const DETAILS: &str = "The run's output is in lift-run.log beside the game.";
