/// One probed source, either console, described enough for the launcher and the build step. The probe
/// reads only the bytes it needs (docs/01-PLAN.md, slice P1); `icon_png` carries the decoded-bytes-free
/// `icon0.png` file content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub console: Console,
    pub title_id: String,
    pub title: String,
    pub version: String,
    pub content_id: String,
    pub icon_png: Vec<u8>,
    pub source: SourcePath,
    pub layout: Layout,
}

/// Which console a source belongs to. The package reader is console-neutral: one `\x7FCNT` entry-table
/// reader serves both consoles' packages (docs/02 section 2.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Console {
    Ps4,
    Ps5,
}

impl std::fmt::Display for Console {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Console::Ps4 => write!(f, "PS4"),
            Console::Ps5 => write!(f, "PS5"),
        }
    }
}

/// The kind of source a path was recognised as, by its own bytes, never by name order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// A PS4 `.pkg` (`\x7FCNT`), fake or retail (retail refused later, by name, at the PFS key digest).
    Pkg4,
    /// A PS5 `.pkg` (`\x7FFIH`) with its embedded `\x7FCNT` container.
    Pkg5,
    /// An extracted game folder.
    Folder,
}

/// Where a probed source lives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePath {
    pub kind: SourceKind,
    pub path: String,
}

/// How a folder source is laid out, found by the files present, never by name order
/// (docs/02 section 2.10: a plain `/app0` tree, or a dump tool's `app0` + `source` + `sce_sys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Executables and `sce_module` beside `sce_sys` at the folder root.
    Plain,
    /// A dump tool's layout: `app0` (assets), `source` (executables), `sce_sys` (metadata).
    Dumped,
}
