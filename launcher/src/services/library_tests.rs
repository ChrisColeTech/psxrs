//! The library file: a round trip, unknown keys kept, a corrupt file left alone, the defaults.

use super::library_file::{Store, load, save};
use super::library_ops::add;
use super::services_tests::{tmp, write};
use super::sources::game_from_source;
use crate::model::library::Library;

#[test]
fn library_round_trip_and_corruption() {
    let (_t, dir) = tmp();
    let file = format!("{dir}/nested/library.json");
    let mut lib = Library::new(&file);
    let mut game = game_from_source(&format!("{dir}/My Game [v1].pkg"), "");
    (game.cover, game.background, game.workers, game.title_id) = (
        "art.png".into(),
        "wallpaper.png".into(),
        3,
        "CUSA03235".into(),
    );
    assert!(add(&mut lib, game.clone()));
    (lib.jobs, lib.view_mode, lib.cover_width) = (4, 1, 220);
    (lib.show_background, lib.color_mode, lib.accent_color) =
        (false, "light".into(), "violet".into());
    lib.psxrs_build = "D:/psxrs/psxrs-build.exe".into();
    save(&lib, &mut Store::default()).unwrap();
    let mut loaded = Library::new(&file);
    load(&mut loaded, &mut Store::default()).unwrap();
    let g = &loaded.games[0];
    assert_eq!(
        (g.source.as_str(), g.title.as_str(), g.background.as_str()),
        (game.source.as_str(), "My Game", "wallpaper.png")
    );
    assert_eq!((g.workers, g.title_id.as_str()), (3, "CUSA03235"));
    assert_eq!(
        (loaded.jobs, loaded.view_mode, loaded.cover_width),
        (4, 1, 220)
    );
    assert!(!loaded.show_background);
    assert_eq!(
        (loaded.color_mode.as_str(), loaded.accent_color.as_str()),
        ("light", "violet")
    );
    assert_eq!(loaded.psxrs_build, "D:/psxrs/psxrs-build.exe");
    assert!(!add(&mut loaded, game));
    std::fs::write(&file, b"bad json").unwrap();
    let (mut broken, mut store) = (Library::new(&file), Store::default());
    assert!(load(&mut broken, &mut store).is_err());
    assert!(save(&broken, &mut store).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"bad json");
}

/// A new library is blue; keys this launcher does not know survive a save; a game without an id
/// or a title, or with an id seen before, is skipped.
#[test]
fn defaults_and_unknown_keys() {
    let (_t, dir) = tmp();
    let file = format!("{dir}/library.json");
    let fresh = Library::new(&file);
    assert_eq!((fresh.accent_color.as_str(), fresh.jobs), ("blue", 8));
    let text = r#"{"schema": 1, "futureKey": [1, "two"], "jobs": 500, "colorMode": "sepia",
        "games": [{"id": "a", "title": "A", "gameFuture": true}, {"id": "a", "title": "Again"},
        {"id": "", "title": "No id"}, {"id": "b"}]}"#;
    write(&file, text.as_bytes());
    let mut lib = Library::new(&file);
    load(&mut lib, &mut Store::default()).unwrap();
    assert_eq!(lib.games.len(), 1);
    assert_eq!((lib.jobs, lib.color_mode.as_str()), (64, "dark"));
    assert_eq!(lib.accent_color, "blue");
    save(&lib, &mut Store::default()).unwrap();
    let back: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(back["futureKey"], serde_json::json!([1, "two"]));
    assert_eq!(back["games"][0]["gameFuture"], true);
    assert_eq!(back["schema"], 1);
    let mut missing = Library::new(&format!("{dir}/none.json"));
    assert!(load(&mut missing, &mut Store::default()).is_ok() && missing.games.is_empty());
    write(&file, br#"{"schema": 2, "games": []}"#);
    assert!(load(&mut Library::new(&file), &mut Store::default()).is_err());
}
