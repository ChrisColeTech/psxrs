//! A source's card at Add game (docs/03 §3): psxrs-build's `info <source> --icon <png>` gives the
//! title, the title ID and the icon; a source it cannot read is added under its file name, and
//! psxrs-build's reason is said.

mod common;

use common::*;
use psxrs_launcher::services::source_card::{self, SourceCard};
use psxrs_launcher::services::toolchain::Toolchain;

#[test]
fn a_package_gets_its_title_id_and_icon() {
    let (_t, dir) = tmp();
    let source = package(&dir, "Tetris Forever");
    let card = source_card::card(&fake_tools(), &source, "card-1")
        .unwrap()
        .unwrap();
    let SourceCard {
        icon,
        title,
        title_id,
    } = card;
    assert_eq!(
        (title.as_str(), title_id.as_str()),
        ("Tetris Forever (fake)", "CUSA00001")
    );
    assert!(icon.ends_with("psxrs-cards/card-1.png"), "{icon}");
    assert_eq!(std::fs::read(&icon).unwrap(), png());
    // no psxrs-build: no card at all
    assert!(source_card::card(&Toolchain::default(), &source, "card-2").is_none());
}

#[test]
fn a_source_without_an_icon_is_added_and_says_why() {
    let (_t, dir) = tmp();
    let source = format!("{dir}/No icon.pkg");
    write(&source, b"\x7FFIH\0\0\0\0");
    let why = source_card::card(&fake_tools(), &source, "c")
        .unwrap()
        .unwrap_err();
    assert!(why.contains("no icon0.png"), "{why}");
    let mut app = app_with(&dir, vec![]);
    assert!(app.import_source(&source, false, ""));
    let g = &app.lib.games[0];
    assert_eq!((g.title.as_str(), g.cover.as_str()), ("No icon", ""));
    let said = app
        .console
        .lines
        .iter()
        .any(|l| l.contains("could not read No icon.pkg"));
    assert!(said, "{:?}", app.console.lines);
}
