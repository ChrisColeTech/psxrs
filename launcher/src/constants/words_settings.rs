//! What Properties and Settings say.

pub const PROPERTIES_TITLE: &str = " — Properties";
pub const ADD_TITLE: &str = "Add game";
pub const PROPERTIES_TABS: [&str; 3] = ["General", "Build", "Artwork"];
pub const SETTINGS_TITLE: &str = "psxrs — Settings";
pub const SETTINGS_TABS: [&str; 3] = ["Engine", "Build defaults", "Appearance"];
pub const APPLY: &str = "Apply";
/// A message's one button: it acknowledges (every dialog ends with a primary).
pub const OK: &str = "OK";

pub const MISSING_TITLE: &str = "Missing details";
pub const MISSING: &str = "A title and build folder are required.";
pub const ARTWORK_TITLE: &str = "Cannot load artwork";
pub const PATHS_NOTE: &str = "The game's data is read in place from its package or folder while \
    it plays; the build folder holds no copy of it. Changing the source requires a rebuild.";
pub const ARTWORK_NOTE: &str = "The background follows your selected game and is dimmed behind \
    the gallery. Leave it empty to use the cover. Clear both paths to restore generated artwork.";
pub const USE_DEFAULT: &str = "Use default";
pub const NOT_BUILT: &str = "Not built";
pub const CHOOSE_FOLDER: &str = "Choose game folder…";
pub const OPEN_SETTINGS_FILE: &str = "Open game settings file";

pub const ENGINE_ROW: &str = "Engine";
pub const CHECKS_ROW: &str = "Checks";
pub const CHECK_AGAIN: &str = "Check again";
pub const PSXRS_ROW: &str = "psxrs-build";
pub const PSXRS_TIP: &str = "The psxrs-build this launcher builds and plays games with. Left \
    empty, it is PSXRS_BUILD or the psxrs-build beside this launcher; choose another for a \
    development build. Its status below says whether it was found, whether it runs, and what \
    its doctor checks.";
pub const CHECKS_TIP: &str = "What psxrs-build doctor checks on this machine: the compiler lift \
    builds use and the free memory for compilers.";
pub const PSXRS_PLACEHOLDER: &str = "PSXRS_BUILD, or psxrs-build beside this launcher";
pub const PSXRS_PICK: &str = "Choose psxrs-build";
pub const PSXRS_CHECKING: &str = "{}: checking…";
pub const PSXRS_SILENT: &str = "it did not start, or did not answer within {} s";
pub const PSXRS_NOT_RUNNING: &str = "{}: does not run ({})";
pub const PSXRS_NO_DOCTOR: &str =
    "{}: runs, but has no doctor (a psxrs-build from before its launcher contract)";
pub const PSXRS_READY: &str = "{}: runs; all checks passed";
pub const PSXRS_FAILED: &str = "{}: runs; a check failed: {}";
pub const PSXRS_MISSING_TITLE: &str = "psxrs-build not found";
pub const PSXRS_MISSING: &str = "Select psxrs-build{} or the folder that holds it.";
pub const OUTPUT_PLACEHOLDER: &str = "Empty: create builds beside the source package or folder";
pub const WORKERS_ROW: &str = "Compiler workers";
pub const WORKERS_TIP: &str = "How many compiler processes a build runs at once.";
pub const BACKGROUND_TIP: &str = "The selected game's artwork, dimmed behind the gallery.";
pub const BACKDROP: &str = "Show selected game artwork behind the gallery";
pub const LIBRARY_FILE: &str = "Library file:\n";
pub const LIBRARY_NOTE: &str = "The file that lists your games and these settings.";
pub const ABOUT_GAME_NOTE: &str = "What the launcher knows about this game: the kind of source it \
    comes from, its title ID, and whether its build is current.";
pub const BUSY_TITLE: &str = "Build in progress";
pub const BUSY: &str =
    "Engine/build defaults cannot change during a build. Appearance can still be changed.";
