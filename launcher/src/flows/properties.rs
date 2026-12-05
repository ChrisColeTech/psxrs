//! Properties and Add game (`editGame`, `showProperties`): a Draft of the game's fields; Apply
//! checks the title, the build folder and the artwork, then copies what changed into the entry.

use super::App;
use crate::constants::words_settings as w;
use crate::model::game::Game;
use crate::model::names::output_name_for;
use crate::model::path_text::{absolute, display, from_native, native};
use crate::services::artwork_decode;

#[derive(Clone, Debug, PartialEq)]
pub struct PropertiesDraft {
    pub game: Game,
    pub adding: bool,
    /// running or building: Build is read-only
    pub locked: bool,
    pub tab: usize,
    pub title: String,
    pub source: String,
    pub build_dir: String,
    pub output_name: String,
    pub workers: i64,
    pub cover: String,
    pub background: String,
    pub status: String,
}

impl PropertiesDraft {
    pub fn new(app: &App, game: Game, tab: usize, adding: bool) -> PropertiesDraft {
        PropertiesDraft {
            adding,
            locked: app.busy(&game.id),
            tab: tab.min(w::PROPERTIES_TABS.len() - 1),
            title: game.title.clone(),
            source: if game.source.is_empty() {
                String::new()
            } else {
                native(&game.source)
            },
            build_dir: display(&game.build_dir),
            output_name: game.output_name.clone(),
            workers: game.workers,
            cover: game.cover.clone(),
            background: game.background.clone(),
            status: if adding {
                w::NOT_BUILT.into()
            } else {
                app.status_of(&game)
            },
            game,
        }
    }

    /// The game as edited, or (title, text) of the refusal.
    pub fn accept(&self) -> Result<Game, (String, String)> {
        if self.title.trim().is_empty() || self.build_dir.trim().is_empty() {
            return Err((w::MISSING_TITLE.into(), w::MISSING.into()));
        }
        for (new, old) in [
            (self.cover.trim(), &self.game.cover),
            (self.background.trim(), &self.game.background),
        ] {
            if !new.is_empty() && new != old {
                artwork_decode::decode(new)
                    .map_err(|e| (w::ARTWORK_TITLE.to_string(), format!("{e}\n{new}")))?;
            }
        }
        let mut g = self.game.clone();
        g.title = self.title.trim().into();
        g.source = if self.source.trim().is_empty() {
            String::new()
        } else {
            absolute(self.source.trim())
        };
        g.build_dir = absolute(self.build_dir.trim());
        if self.adding {
            g.output_name = output_name_for(&self.output_name);
        }
        g.workers = self.workers.clamp(0, 64);
        (g.cover, g.background) = (
            from_native(self.cover.trim()),
            from_native(self.background.trim()),
        );
        Ok(g)
    }
}
