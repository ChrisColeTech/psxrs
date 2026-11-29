//! Pure folder-layout recognition. The service supplies facts from the filesystem; this module
//! decides from those facts rather than from directory names (docs/00 section 3).

use crate::model::game::{Console, Layout};

/// Files and directories relevant to recognizing a game folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presence {
    pub root_eboot: bool,
    pub root_module: bool,
    pub sfo: bool,
    pub json: bool,
    pub app0: bool,
    pub source_eboot: bool,
}

/// A recognized layout and the metadata format that establishes its console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderKind {
    pub console: Console,
    pub layout: Layout,
}

/// Recognizes only layouts whose required metadata and executable facts are present.
pub fn detect(presence: Presence) -> Option<FolderKind> {
    if presence.sfo && presence.root_eboot && presence.root_module {
        return Some(FolderKind {
            console: Console::Ps4,
            layout: Layout::Plain,
        });
    }
    if presence.json && presence.app0 && presence.source_eboot {
        return Some(FolderKind {
            console: Console::Ps5,
            layout: Layout::Dumped,
        });
    }
    if presence.json && presence.root_eboot {
        return Some(FolderKind {
            console: Console::Ps5,
            layout: Layout::Plain,
        });
    }
    None
}
