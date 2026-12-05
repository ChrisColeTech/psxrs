//! Adding games: a package or folder (through the Add game window), dropped files.

use super::App;
use super::properties::PropertiesDraft;
use super::surface::Surface;
use crate::constants::{words_contexts as c, words_library as w};
use crate::model::fill::fill;
use crate::model::game::Game;
use crate::model::path_text::{absolute, file_name, same_path};
use crate::services::pickers::{self, Pick};
use crate::services::{library_ops, source_card, sources};

impl App {
    pub(super) fn pick_games(&mut self) {
        for f in pickers::files(&Pick {
            title: w::PICK_GAME,
            filter: Some(w::GAME_FILTER),
            start: "",
        }) {
            self.import_source(&f, true, "");
        }
    }
    pub(super) fn pick_folder(&mut self) {
        if let Some(d) = pickers::folder(&Pick {
            title: w::PICK_FOLDER,
            filter: None,
            start: "",
        }) {
            self.import_source(&d, true, "");
        }
    }

    /// A source: checked, then (interactive) the Add game window, else added as it is. `output` is
    /// `--build-output`. A source already in the library is selected.
    pub fn import_source(&mut self, source: &str, interactive: bool, output: &str) -> bool {
        if let Err(e) = sources::valid_source(source) {
            self.message(c::ADD, w::CANNOT_ADD, &e, true);
            return false;
        }
        let mut game = sources::game_from_source(source, &self.lib.output_root);
        if let Some(g) = self
            .lib
            .games
            .iter()
            .find(|g| same_path(&g.source, &game.source))
        {
            self.selected = g.id.clone();
            return true;
        }
        // its card: its title, title ID and icon, read by psxrs-build (found now if the start-up
        // search has not answered yet)
        if !self.tools_checked {
            self.refresh_tools_now();
        }
        match source_card::card(&self.tools, source, &game.id) {
            Some(Ok(card)) => {
                sources::retitle(&mut game, &card.title, &self.lib.output_root);
                (game.cover, game.title_id) = (card.icon, card.title_id);
            }
            Some(Err(why)) => self
                .console
                .push(fill(w::NO_CARD, &[&file_name(source), &why])),
            None => {}
        }
        if !output.is_empty() {
            game.build_dir = absolute(output);
        }
        if interactive {
            let draft = PropertiesDraft::new(self, game, 0, true);
            self.surfaces.push(Surface::Properties(Box::new(draft)));
            return true;
        }
        self.add_game(game, false)
    }

    /// The Add game window's Add: refused for a duplicate source or executable.
    pub fn add_game(&mut self, game: Game, interactive: bool) -> bool {
        let id = game.id.clone();
        if !library_ops::add(&mut self.lib, game) {
            if interactive {
                self.message(c::ADD, w::ALREADY_TITLE, w::ALREADY, false);
            }
            return false;
        }
        self.own_artwork(&id);
        self.selected = id;
        self.save();
        self.refresh_facts();
        true
    }

    /// Files and folders dropped on the window: each is added (through the Add game window).
    pub fn drop_files(&mut self, files: &[String]) {
        for path in files {
            self.import_source(path, true, "");
        }
    }
}
