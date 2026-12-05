//! Adding to the library: a new entry (`Library::add`).

use crate::model::game::Game;
use crate::model::library::Library;
use crate::model::path_text::same_path;

/// Refuses a duplicate source or executable.
pub fn add(lib: &mut Library, game: Game) -> bool {
    let duplicate = lib.games.iter().any(|g| {
        (!game.source.is_empty() && same_path(&g.source, &game.source))
            || same_path(&g.executable(), &game.executable())
    });
    if !duplicate {
        lib.games.push(game);
    }
    !duplicate
}
