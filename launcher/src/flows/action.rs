//! Every user command: menus, context menus, shortcuts, card buttons and command-line flags produce
//! these, and `dispatch` handles them.

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    AddGame,
    AddFolder,
    Settings(usize),
    Exit,
    Play,
    Stop,
    Build,
    /// Relink host: the build's image linked again with this psxrs-build, nothing compiled
    Relink,
    Properties(usize),
    RemoveGame,
    ViewMode(i64),
    ToggleFilters,
    ToggleBackground,
    Refresh,
    ViewConsole,
    ToggleConsole,
    About,
    /// a web page in the default browser (About's GitHub)
    OpenUrl(String),
    OpenBuildFolder,
    OpenSaveFolder,
    ViewGameLog,
    OpenBuildLog,
    ClearConsole,
    ToolPopup,
    Select(String),
    Activate,
    CardPrimary(String),
    CardProperties(String),
    CardActivate(String),
    /// answers of question boxes
    /// the game's id, and whether its build is deleted too
    ConfirmRemove(String, bool),
    ConfirmClose,
}

/// What a command-line run waits for: whether the build or relink succeeded.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Smoke(bool),
}
