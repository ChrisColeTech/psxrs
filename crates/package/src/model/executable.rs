//! Executable files exposed by a package or recognized folder layout.

use crate::model::game::Game;

/// One main executable or bundled game module, normalized to plain ELF bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableFile {
    pub path: String,
    pub is_main: bool,
    /// The title loads it while it runs (`sceKernelLoadStartModule`): it is not in `sce_module`.
    pub late: bool,
    pub bytes: Vec<u8>,
}

/// Package metadata and every game-owned executable. Firmware modules are never searched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableSource {
    pub game: Game,
    pub files: Vec<ExecutableFile>,
}
