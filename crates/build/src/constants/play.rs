//! A built game's player (docs/03): what it runs, where it writes, and what its window says.

/// The run goes past the startup boundary to the game's first stop (lift-run reads this).
pub const CONTINUE_ENV: &str = "PSXRS_X5_CONTINUE";
/// A folder lift-run writes the run's first flips to, as PNG files.
pub const FRAME_DUMP_ENV: &str = "PSXRS_X6_FRAME_DUMP";
/// A folder lift-run writes every submitted draw command buffer's bytes to, before it runs.
pub const SUBMIT_DUMP_ENV: &str = "PSXRS_X6_SUBMIT_DUMP";
/// `play` and `lift-run`: no audio device is opened.
pub const SILENT_AUDIO: &str = "--silent-audio";
/// What such a run prints on stderr before the game's process starts (a player also begins its
/// lift-run.log with it); run scripts look for it.
pub const AUDIO_IS_SILENT: &str = "audio is silent: --silent-audio was given, so no audio device \
     is opened; buffers are taken at the rate a device would play them";
/// The same when the machine has no audio output device (a disconnected remote session).
pub const NO_AUDIO_DEVICE: &str = "audio is silent: this machine has no audio output device, so \
     none is opened; buffers are taken at the rate a device would play them";
/// The same in a test run, which is silent without the switch.
pub const TEST_RUN_IS_SILENT: &str = "audio is silent: this is a test run, so no audio device is \
     opened; buffers are taken at the rate a device would play them";
/// `play` and `lift-run`: a run in a folder of its own that leaves the owner alone.
pub const TEST_RUN: &str = "--test-run";
pub const TEST_RUN_NEEDS_FOLDER: &str = "test run refused: --test-run needs a folder of its own, \
     as a full path; nothing was started";
/// A test run that can be heard.
pub const SOUND: &str = "--sound";
pub const SOUND_IS_FOR_TEST_RUNS: &str =
    "--sound is for a test run (--test-run) without --silent-audio; nothing was started";
/// Variables that would send a run's files elsewhere. A test run refuses them: its folder has
/// a place for each.
pub const PLACE_ENVS: [&str; 4] = [
    "PSXRS_RUN_DIR",
    "PSXRS_METRICS",
    "PSXRS_SAVE_DIR",
    "PSXRS_DATA_DIR",
];
/// Variables that name a developer's dump folder. In a test run it must be in the run's folder.
pub const DUMP_ENVS: [&str; 3] = [FRAME_DUMP_ENV, SUBMIT_DUMP_ENV, "PSXRS_AGC_DUMP"];
pub const ENV_REFUSED: &str =
    "test run refused: a test run keeps its files in its own folder, but this variable is set:";
pub const NO_LOCAL_DATA: &str = "test run refused: the local application data variable \
     (LOCALAPPDATA on Windows, HOME on macOS) is not set, so the shared saves' \
     place is not known";
/// The lift run's own output, beside the window's run.log.
pub const RUN_LOG: &str = "lift-run.log";
/// The title's Vulkan pipeline cache, beside its package's files (docs/12 F9).
pub const PIPELINE_CACHE: &str = "cache/pipelines.bin";
pub const MANIFEST: &str = "manifest.json";
/// A player `<name>.exe` plays the package in `<name>_data` beside it (nxrs's build layout).
pub const DATA_SUFFIX: &str = "_data";
/// The line the run's error starts with, and the stop it names.
pub const ERROR_PREFIX: &str = "psxrs-build: ";
pub const STOPPED_AT: &str = "lift guest stopped at ";
pub const UNIMPLEMENTED: &str = "Unimplemented ";

pub const RUNNING: &str = "Running the game (lift backend)…";
pub const STOP_UNIMPLEMENTED: &str = "Stopped at {}: psxrs does not implement it yet. ({})";
/// The run's thread ended without writing its end, which only a panic does.
pub const THREAD_ENDED: &str =
    "Stopped: the run's thread ended unexpectedly (a fault in psxrs itself; see its error output).";
pub const STOP_OTHER: &str = "Stopped: {}";
pub const ENDED: &str = "The run ended without a stop.";
pub const NOT_STARTED: &str = "The run did not start: {}";
pub const DETAILS: &str = "The run's output is in {}.";
pub const HOST_DATA_SUFFIX: &str = ".host";
pub const HOST_NOT_READY: &str = "host frame cap unavailable: window adapter not initialized";
