//! What the windows read about a game from the disk: its files. (The UI asks here; it never reads
//! the disk itself.)

use super::App;
use crate::model::path_text::native;
use crate::services::{build_facts, files};

impl App {
    pub fn exists(&self, path: &str) -> bool {
        files::exists(path)
    }
    pub fn has_log(&self) -> bool {
        self.selected_game().is_some_and(build_facts::has_log)
    }
    /// The selected game has saved something (its save folder is there).
    pub fn has_saves(&self) -> bool {
        let root = build_facts::save_root();
        self.selected_game()
            .is_some_and(|g| !build_facts::save_dir(g, &root).is_empty())
    }
    pub fn open_path(&self, path: &str) {
        crate::services::shell_open::open(path);
    }
    pub fn native(&self, path: &str) -> String {
        native(path)
    }
}
