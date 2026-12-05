//! Properties' Apply: what changed copied into the entry (`showProperties`); `--source`.

use super::App;
use super::properties::PropertiesDraft;
use super::surface::Surface;
use crate::constants::words_contexts as c;
use crate::model::game::Game;
use crate::model::path_text::absolute;
use crate::services::sources;

impl App {
    /// `--source`: the Properties source edit as a headless, composable product operation.
    pub fn set_source(&mut self, source: &str) -> Result<String, String> {
        sources::valid_source(source)?;
        let id = self
            .selected_id()
            .ok_or_else(|| "No game is selected".to_string())?;
        if self.busy(&id) {
            return Err("The selected game is running or building".into());
        }
        let path = absolute(source);
        let game = self
            .lib
            .find_mut(&id)
            .ok_or_else(|| "No game is selected".to_string())?;
        game.source = path.clone();
        self.save();
        self.refresh_facts();
        Ok(path)
    }

    pub fn show_properties(&mut self, tab: usize) {
        let Some(game) = self.selected_game().cloned() else {
            return;
        };
        let draft = PropertiesDraft::new(self, game, tab, false);
        self.surfaces.push(Surface::Properties(Box::new(draft)));
    }

    /// Apply (or Add game): true when the window closes.
    pub fn apply_properties(&mut self, draft: &PropertiesDraft) -> bool {
        let edited = match draft.accept() {
            Ok(g) => g,
            Err((title, text)) => {
                let context = if draft.adding { c::ADD } else { c::PROPERTIES };
                self.message(context, &title, &text, true);
                return false;
            }
        };
        if draft.adding {
            self.add_game(edited, true);
            return true;
        }
        let id = draft.game.id.clone();
        self.copy_edits(&id, &edited);
        self.own_artwork(&id);
        self.artwork_epoch += 1;
        self.save();
        self.refresh_facts();
        true
    }

    fn copy_edits(&mut self, id: &str, edited: &Game) {
        let Some(c) = self.lib.find_mut(id) else {
            return;
        };
        (c.title, c.source, c.build_dir) = (
            edited.title.clone(),
            edited.source.clone(),
            edited.build_dir.clone(),
        );
        (c.workers, c.cover, c.background) = (
            edited.workers,
            edited.cover.clone(),
            edited.background.clone(),
        );
    }
}
