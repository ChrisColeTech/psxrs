//! The flags' definitions; `options` reads them.

use clap::{Arg, ArgAction, Command};

pub fn command() -> Command {
    let flag = |name: &'static str, help: &'static str| {
        Arg::new(name)
            .long(name)
            .help(help)
            .action(ArgAction::SetTrue)
    };
    let value = |name: &'static str, v: &'static str, help: &'static str| {
        Arg::new(name)
            .long(name)
            .value_name(v)
            .help(help)
            .num_args(1)
    };
    Command::new("psxrs")
        .about("psxrs — PS4 and PS5 game library and build launcher")
        .version(env!("PSXRS_VERSION"))
        .arg(value("library", "file", "Use a specific library file"))
        .arg(flag("demo", "Show a non-persistent preview library"))
        .arg(flag("list-view", "Start in the details-list view"))
        .arg(flag("show-console", "Show the build-output dock"))
        .arg(flag(
            "show-properties",
            "Open the selected game's Properties dialog",
        ))
        .arg(flag(
            "show-filters",
            "Open the library search and filter popout",
        ))
        .arg(value(
            "preview-theme",
            "mode",
            "Preview dark or light mode without saving",
        ))
        .arg(value(
            "preview-accent",
            "color",
            "Preview an accent without saving",
        ))
        .arg(value(
            "select-title",
            "title",
            "Select a library game by display title",
        ))
        .arg(value(
            "source",
            "package",
            "Set the --select-title game's package or game folder, \
            saved before --build",
        ))
        .arg(value("check-image", "file", "Validate an artwork image"))
        .arg(flag("show-appearance", "Open appearance settings"))
        .arg(value(
            "properties-tab",
            "index",
            "Tab for --show-properties (0 General, 1 Build, \
            2 Artwork)",
        ))
        .arg(flag(
            "build",
            "Build the --select-title game with its saved options and exit",
        ))
        .arg(flag(
            "relink",
            "Relink the --select-title game's build with the current \
            psxrs-build (after a host change: the game's code is not translated or compiled \
            again) and exit",
        ))
        .arg(value(
            "psxrs-build",
            "exe",
            "psxrs-build to use instead of PSXRS_BUILD or the one \
            beside the launcher, saved in the library (empty: found)",
        ))
        .arg(value(
            "show-menu",
            "name",
            "Open a menu of the title bar (File, Game, View, Help)",
        ))
        .arg(value(
            "screenshot",
            "png",
            "Save a launcher preview and exit",
        ))
        .arg(value(
            "screenshot-delay",
            "ms",
            "Milliseconds before --screenshot grabs the window \
            (default 1100)",
        ))
        .arg(value(
            "record",
            "folder",
            "Save the window's frames to a folder while it is open \
            (up to 12 a second, numbered PNG files; frames.times lists each one's unix time)",
        ))
        .arg(flag(
            "show-engine-settings",
            "Open Settings > Engine (psxrs-build doctor runs \
            there)",
        ))
        .arg(flag(
            "doctor",
            "Run psxrs-build doctor for the configured psxrs-build, print its \
            checks and exit (0 = all ok)",
        ))
        .arg(value(
            "smoke-build",
            "input",
            "Add a package or game folder to the --library and \
            build it into --build-output, then exit (diagnostics)",
        ))
        .arg(value(
            "build-output",
            "directory",
            "Output folder for --smoke-build",
        ))
        .arg(
            value(
                "show-window",
                "name",
                "Open a window: remove (Remove from library), about, \
            build-settings (Settings > Build defaults), tool (the Build tools popover), \
            close-build (the question a close during a build asks)",
            )
            .value_parser(["remove", "about", "build-settings", "tool", "close-build"]),
        )
        .arg(value(
            "show-add",
            "package",
            "Open the Add game window for a package or game \
            folder",
        ))
}
