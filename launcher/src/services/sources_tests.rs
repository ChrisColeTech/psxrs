//! What can be added: a package by its magic, a game folder by its files (docs/03 §2); a new
//! entry's names and build folder.

use super::services_tests::{tmp, write};
use super::source_card::{is_game_folder, is_package};
use super::sources::{game_from_source, retitle, title_for_source, valid_source};

#[test]
fn packages_are_known_by_their_magic() {
    let (_t, dir) = tmp();
    let ps4 = format!("{dir}/Game PS4.pkg");
    let ps5 = format!("{dir}/Game PS5.pkg");
    let renamed = format!("{dir}/Not a package.pkg");
    let other = format!("{dir}/Game.nsp");
    write(&ps4, b"\x7FCNT\0\0\0\0");
    write(&ps5, b"\x7FFIH\0\0\0\0");
    write(&renamed, b"PFS0\0\0\0\0");
    write(&other, b"\x7FCNT\0\0\0\0");
    assert!(is_package(&ps4) && is_package(&ps5));
    assert!(valid_source(&ps4).is_ok() && valid_source(&ps5).is_ok());
    let refused = valid_source(&renamed).unwrap_err();
    assert!(refused.contains("Not a package.pkg"), "{refused}");
    assert!(!is_package(&other) && valid_source(&other).is_err());
    assert!(valid_source(&format!("{dir}/missing.pkg")).is_err());
}

#[test]
fn game_folders_are_known_by_their_files() {
    let (_t, dir) = tmp();
    let plain = format!("{dir}/CUSA03235");
    write(&format!("{plain}/eboot.bin"), b"\x7FELF");
    write(&format!("{plain}/sce_sys/param.sfo"), b"\0PSF");
    let dump = format!("{dir}/PPSA25646-app");
    std::fs::create_dir_all(format!("{dump}/app0")).unwrap();
    write(&format!("{dump}/sce_sys/param.json"), b"{}");
    let half = format!("{dir}/half");
    write(&format!("{half}/eboot.bin"), b"\x7FELF");
    assert!(is_game_folder(&plain) && valid_source(&plain).is_ok());
    assert!(is_game_folder(&dump) && valid_source(&dump).is_ok());
    assert!(!is_game_folder(&half));
    assert!(valid_source(&half).unwrap_err().contains("game folder"));
}

#[test]
fn a_new_entry_builds_beside_its_source() {
    let (_t, dir) = tmp();
    let source = format!("{dir}/Tetris Forever [PPSA25646].pkg");
    write(&source, b"\x7FFIH");
    assert_eq!(title_for_source(&source), "Tetris Forever");
    let mut g = game_from_source(&source, "");
    assert_eq!(g.output_name, "Tetris Forever");
    assert_eq!(g.build_dir, format!("{dir}/psxrs/Tetris Forever"));
    let elsewhere = game_from_source(&source, &format!("{dir}/Builds"));
    assert_eq!(
        elsewhere.build_dir,
        format!("{dir}/Builds/psxrs/Tetris Forever")
    );
    retitle(&mut g, "  ", "");
    assert_eq!(g.title, "Tetris Forever");
    retitle(&mut g, "TETRIS\u{ae} FOREVER", "");
    assert_eq!(
        (g.title.as_str(), g.output_name.as_str()),
        ("TETRIS\u{ae} FOREVER", "TETRIS FOREVER")
    );
    assert_eq!(g.build_dir, format!("{dir}/psxrs/TETRIS FOREVER"));
}
