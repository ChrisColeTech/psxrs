//! Opening a game's folders and files with the system: its build folder, its saves, the
//! player's run.log, the build log.

use super::App;
use crate::constants::{words_contexts as c, words_play as w};
use crate::services::{build_facts, files, shell_open};

impl App {
    pub(super) fn open_folder(&mut self, saves: bool) {
        let Some(g) = self.selected_game() else {
            return;
        };
        let path = if saves {
            build_facts::save_dir(g, &build_facts::save_root())
        } else {
            g.build_dir.clone()
        };
        if !path.is_empty() && files::is_dir(&path) {
            shell_open::open(&path);
        } else {
            let (context, text) = if saves {
                (c::SAVE_FOLDER, w::NO_SAVES)
            } else {
                (c::BUILD_FOLDER, w::NO_BUILD)
            };
            self.message(context, w::NO_FOLDER_TITLE, text, false);
        }
    }

    /// The player's `run.log` (in `<name>_data.host`).
    pub(super) fn open_game_log(&mut self) {
        let Some(g) = self.selected_game() else {
            return;
        };
        let path = g.run_log();
        if files::exists(&path) {
            shell_open::open(&path);
        } else {
            self.message(c::GAME_LOG, w::NO_FILE_TITLE, w::NO_FILE, false);
        }
    }

    /// The building game's log, else the selected game's.
    pub(super) fn open_build_log(&mut self) {
        let id = self
            .build
            .as_ref()
            .map(|b| b.game.id.clone())
            .unwrap_or_else(|| self.selected.clone());
        if let Some(g) = self.lib.find(&id) {
            shell_open::open(&g.build_log());
        }
    }
}
