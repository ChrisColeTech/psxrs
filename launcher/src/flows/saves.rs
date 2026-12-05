//! Remove from library (`removeGame`): the entry, and with it (when asked) its build folder.

use super::surface::{Ask, Check};
use super::{Action, App};
use crate::constants::{words_contexts as c, words_library as l};
use crate::model::fill::fill;
use crate::model::path_text::native;
use crate::services::{build_folder, files, platform};

/// "1.4 GB", "312 MB".
fn size_text(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        format!("{} MB", bytes.div_ceil(1_048_576))
    }
}

impl App {
    /// Asks first; the package and the saves are never deleted. With a build on disk the question
    /// offers to delete it too (ticked).
    pub fn remove_game(&mut self) {
        let Some(g) = self.selected_game() else {
            return;
        };
        if self.busy(&g.id) {
            return;
        }
        let (id, heading) = (g.id.clone(), fill(l::REMOVE_HEADING, &[&g.title]));
        let ask = Ask::new(l::REMOVE_TITLE, &heading, l::REMOVE_TEXT, l::REMOVE_VERB);
        let yes = Action::ConfirmRemove(id.clone(), false);
        if !files::is_dir(&g.build_dir) {
            self.question(ask, yes, None, false);
            return;
        }
        let size = size_text(build_folder::folder_size(&g.build_dir));
        let check = Check {
            label: fill(l::DELETE_BUILD, &[&size]),
            tip: fill(l::DELETE_BUILD_TIP, &[&native(&g.build_dir)]),
            on: true,
            yes_on: Action::ConfirmRemove(id, true),
        };
        self.question_checked(ask, yes, check);
    }

    /// The answer: the entry goes; with `delete`, its build folder is deleted first (refused while
    /// it runs or builds, the entry then stays).
    pub fn confirm_remove(&mut self, id: &str, delete: bool) {
        let Some(game) = self.lib.find(id).cloned() else {
            return;
        };
        if delete {
            let running = platform::find_running_games(std::slice::from_ref(&game));
            if self.busy(id) || running.contains_key(id) {
                self.message(c::REMOVE, l::DELETE_TITLE, l::DELETE_BUSY, true);
                return;
            }
            if let Err(err) = build_folder::delete_build(&game) {
                return self.message(c::REMOVE, l::DELETE_TITLE, &err, true);
            }
        }
        self.lib.games.retain(|g| g.id != id);
        crate::services::artwork_store::remove_copies(&self.artwork_folder(), id);
        self.selected.clear();
        self.save();
    }
}
