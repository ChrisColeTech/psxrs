//! `library.json` on disk: a missing file is an empty library; an unreadable or invalid one is an
//! error and is never overwritten; written atomically.

use super::files::write_atomic;
use crate::constants::words_library as w;
use crate::model::json_fields::int_of;
use crate::model::library::Library;
use crate::model::library_json;
use crate::model::path_text::parent;
use crate::model::{game_json, qtjson};
use serde_json::Value;

/// Whether the file may be written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Store {
    pub writable: bool,
}
impl Default for Store {
    fn default() -> Self {
        Store { writable: true }
    }
}

/// Reads `lib.path` into `lib`. An error leaves the store unwritable.
pub fn load(lib: &mut Library, store: &mut Store) -> Result<(), String> {
    let bytes = match std::fs::read(&lib.path) {
        Ok(b) => b,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            store.writable = false;
            return Err(err.to_string());
        }
    };
    let doc: Option<Value> = serde_json::from_slice(&bytes).ok();
    let Some(o) = doc
        .as_ref()
        .and_then(Value::as_object)
        .filter(|o| int_of(o, "schema", 0) == 1)
    else {
        store.writable = false;
        return Err(format!("{}{}", w::INVALID_FILE, lib.path));
    };
    library_json::settings_from(o, lib);
    lib.games.clear();
    for value in o
        .get("games")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let game = game_json::from_json(value);
        if !game.id.is_empty() && !game.title.is_empty() && lib.find(&game.id).is_none() {
            lib.games.push(game);
        }
    }
    Ok(())
}

/// Writes the library: sorted keys, 4-space indent, atomically.
pub fn save(lib: &Library, store: &mut Store) -> Result<(), String> {
    if !store.writable {
        return Err(w::NOT_WRITABLE.into());
    }
    std::fs::create_dir_all(parent(&lib.path)).map_err(|_| w::NO_DIRECTORY.to_string())?;
    write_atomic(
        &lib.path,
        qtjson::to_string(&library_json::to_json(lib)).as_bytes(),
    )
}
