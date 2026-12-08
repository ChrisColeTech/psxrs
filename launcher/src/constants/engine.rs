//! psxrs-build's launcher contract (docs/03) and the names the build folder uses.

/// The program the launcher drives, and the variable a development one is named by.
pub const PSXRS_BUILD_NAME: &str = "psxrs-build";
pub const ENV_PSXRS_BUILD: &str = "PSXRS_BUILD";
/// What psxrs-build reads: a package by its magic (`\x7FCNT`, or `\x7FFIH` around one), or a game
/// folder by the files its probe requires (`crates/package` `formats::folder::detect`): a PS4
/// root, a dump tool's PS5 layout, a PS5 root.
pub const PSXRS_PACKAGE_MAGICS: [&[u8]; 2] = [b"\x7FCNT", b"\x7FFIH"];
pub const PSXRS_FOLDER_FILES: [&[&str]; 3] = [
    &["eboot.bin", "sce_module", "sce_sys/param.sfo"],
    &["app0", "source/eboot.bin", "sce_sys/param.json"],
    &["eboot.bin", "sce_sys/param.json"],
];
/// In a build's data folder (`<name>_data`, its package): the lifted program and the manifest. The
/// image is the runner `lift-image.exe` on Windows, the dylib the player loads elsewhere
/// (docs/13 §4.6/§4.8).
#[cfg(windows)]
pub const PSXRS_IMAGE: &str = "lift-image.exe";
#[cfg(not(windows))]
pub const PSXRS_IMAGE: &str = "lift-image.dylib";
pub const PSXRS_MANIFEST: &str = "manifest.json";
/// The player keeps its psxrs.ini and logs in `<name>_data.host` beside the package (docs/03 §5).
pub const HOST_SUFFIX: &str = ".host";
pub const RUN_LOG: &str = "run.log";
pub const PLAYER_SETTINGS: &str = "psxrs.ini";
/// What psxrs-build starts an error's line with.
pub const PSXRS_ERROR: &str = "psxrs-build: ";
/// An engine's exit code for arguments it does not take, a verb it does not have among them.
pub const EXIT_BAD_ARGUMENTS: i32 = 2;
/// A build goes into `<source folder or Build location>\psxrs\<name>` (Windows and Linux).
pub const BUILDS_FOLDER: &str = "psxrs";
/// The default build root on macOS (docs/13 §6): `PSXRS_GAMES_DIR`, else `<repo>/games`.
pub const ENV_GAMES_DIR: &str = "PSXRS_GAMES_DIR";
pub const GAMES_FOLDER: &str = "games";
/// `PSXRS_DATA_DIR`: psxrs's data folder instead of `%LOCALAPPDATA%\psxrs` (development, tests).
/// A game started from the launcher inherits it, so its storage follows.
pub const ENV_DATA_DIR: &str = "PSXRS_DATA_DIR";
/// `psxrs-build info --icon` writes a source's icon into `<temp>\psxrs-cards\<entry id>.png`;
/// adding the game copies it into the artwork folder.
pub const CARDS_FOLDER: &str = "psxrs-cards";
pub const DATA_FOLDER: &str = "psxrs";
pub const LIBRARY_FILE: &str = "library.json";
/// Where a game's saves are (`<save root>\<user>\<title id>`): `PSXRS_SAVE_DIR`, else this inside
/// `%LOCALAPPDATA%` (the player's `save_root`).
pub const ENV_SAVE_DIR: &str = "PSXRS_SAVE_DIR";
pub const SAVES_FOLDER: [&str; 2] = ["psxrs", "savedata"];
pub const NOT_A_BUILD: &str = "Not deleted: this folder is not a build of this game, or it holds the \
                               game's package: ";
/// Covers and backgrounds are copied into `<data folder>\artwork\<entry id>-<kind>.<ext>`.
pub const ARTWORK_FOLDER: &str = "artwork";
/// The kinds, in the copies' names: the cover first.
pub const ART_KINDS: [&str; 2] = ["cover", "background"];
/// Before the start's first artwork repoint, the library file is copied here (once).
pub const PRE_ARTWORK_BACKUP: &str = "library.pre-artwork.json";

#[cfg(windows)]
pub const EXECUTABLE_SUFFIX: &str = ".exe";
#[cfg(not(windows))]
pub const EXECUTABLE_SUFFIX: &str = "";

/// The `@progress` stages psxrs-build prints (docs/03 §3) and what the launcher calls them.
pub const STAGES: [(&str, &str); 5] = [
    ("load", "Opening the game"),
    ("translate", "Translating x86-64 code"),
    ("generate", "Writing native C"),
    ("compile", "Compiling native code"),
    ("link", "Linking the game"),
];
pub const STARTING: &str = "Starting psxrs-build";
pub const STOPPING: &str = "Stopping build processes";
