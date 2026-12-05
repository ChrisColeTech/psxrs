//! What the library, sources and the main window say.

pub const INVALID_FILE: &str =
    "The library file is invalid or from an unsupported version. It was left untouched: ";
pub const NOT_WRITABLE: &str = "Library could not be loaded; refusing to overwrite it.";
pub const NO_DIRECTORY: &str = "Cannot create the library directory.";
pub const LOAD_FAILED: &str = "Library could not be loaded";
pub const SAVE_FAILED: &str = "Could not save library";
pub const NOT_GAME_FOLDER: &str = "This folder is not a PS4 or PS5 game folder: psxrs-build reads \
    a folder holding eboot.bin with sce_sys/param.sfo and sce_module (PS4) or with \
    sce_sys/param.json (PS5), or a dump tool's app0, source/eboot.bin and sce_sys/param.json.";
pub const NOT_PACKAGE: &str = "{} is not a PS4 or PS5 package (no \\x7FCNT or \\x7FFIH header).";
pub const NOT_SOURCE: &str = "Select a PS4 or PS5 package (.pkg) or a game folder.";
pub const NO_CARD: &str = "Card art: psxrs-build could not read {}'s icon and title: {}";
pub const UNTITLED: &str = "Untitled game";
pub const DEFAULT_NAME: &str = "Game";
pub const CANNOT_ADD: &str = "Cannot add game";
pub const ALREADY_TITLE: &str = "Already in library";
pub const ALREADY: &str = "That package or game folder is already in the library.";
pub const REMOVE_TITLE: &str = "Remove from library";
pub const REMOVE_HEADING: &str = "Remove “{}” from the library?";
pub const REMOVE_TEXT: &str = "The game's package or folder is never deleted, nor are its saves.";
pub const REMOVE_VERB: &str = "Remove";
pub const DELETE_BUILD: &str = "Also delete the build ({})";
pub const DELETE_BUILD_TIP: &str = "Deletes the build folder {} (the player, its package and its \
    settings and logs). Saves are kept apart from builds and stay. Unticked, every file stays \
    where it is.";
pub const DELETE_TITLE: &str = "Cannot delete the build";
pub const DELETE_BUSY: &str = "The game is running or building. Stop it, then remove it again.";
pub const EMPTY: &str = "Your library is empty.\n\nAdd a PS4 or PS5 package (.pkg) or a game \
    folder,\nor drop one into this window.";
pub const NO_MATCH: &str = "No games match these filters.\nPress Ctrl+F to adjust or clear them.";
pub const NO_SELECTION: &str = "No selection";
pub const NOT_LINKED: &str = "Not linked";
pub const GAMES: &str = "{} game{}";
pub const SHOWN_OF: &str = "{} / {} games";
pub const RESULT: &str = "{} of {} games shown";
pub const FILTERS_ACTIVE: &str = "{} active filters — Ctrl+F to edit or clear";
pub const ABOUT: &str = "Build your own PS4 and PS5 games into native PC programs, and play them, \
    from one library.\nNo games or firmware are included: psxrs reads the packages and folders \
    you dumped yourself.\n\nEngine: psxrs-build (MIT) — see LICENSES/ in the release.";
/// About's own verb (the footer's leading ghost button) and the page it opens in the browser.
pub const GITHUB: &str = "GitHub";
pub const GITHUB_URL: &str = "https://github.com/ChrisColeTech/psxrs";
pub const ABOUT_LINKS: [(&str, &str); 1] = [(GITHUB, GITHUB_URL)];
pub const NO_ARTWORK: &str = "Add artwork";
pub const BAD_ARTWORK: &str = "Image unavailable";
pub const CHOOSE_ARTWORK: &str = "Choose artwork in Properties";
pub const ARTWORK_ERROR: &str = "Cannot load artwork: ";
pub const PICK_GAME: &str = "Add game";
pub const PICK_FOLDER: &str = "Add game folder";
pub const GAME_FILTER: (&str, &[&str]) = ("PS4 and PS5 packages", &["pkg"]);

/// The statuses (`cardState`, `statusFor`).
pub const READY: &str = "Ready to play";
pub const NEEDS_BUILD: &str = "Needs build";
pub const INCOMPLETE: &str = "Build incomplete";
pub const BUILDING: &str = "Building";
pub const RUNNING: &str = "Running";
pub const PREVIEW: &str = "Preview";
pub const BUILD_NEEDED: &str = "Build needed";
