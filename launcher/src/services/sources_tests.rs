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

/// The layouts psxrs-build's probe reads (`formats::folder::detect`): a PS4 root, a dump tool's
/// PS5 layout, a PS5 root (Tetris Forever's folder); a folder missing one required file is not.
#[test]
fn game_folders_are_known_by_their_files() {
    let (_t, dir) = tmp();
    let ps4 = format!("{dir}/CUSA03235");
    write(&format!("{ps4}/eboot.bin"), b"\x7FELF");
    std::fs::create_dir_all(format!("{ps4}/sce_module")).unwrap();
    write(&format!("{ps4}/sce_sys/param.sfo"), b"\0PSF");
    let dump = format!("{dir}/PPSA25646-app");
    std::fs::create_dir_all(format!("{dump}/app0")).unwrap();
    write(&format!("{dump}/source/eboot.bin"), b"\x7FELF");
    write(&format!("{dump}/sce_sys/param.json"), b"{}");
    let ps5 = format!("{dir}/PPSA25646");
    write(&format!("{ps5}/eboot.bin"), b"\x7FELF");
    write(&format!("{ps5}/sce_sys/param.json"), b"{}");
    for folder in [&ps4, &dump, &ps5] {
        assert!(
            is_game_folder(folder) && valid_source(folder).is_ok(),
            "{folder}"
        );
    }
    let no_modules = format!("{dir}/no modules");
    write(&format!("{no_modules}/eboot.bin"), b"\x7FELF");
    write(&format!("{no_modules}/sce_sys/param.sfo"), b"\0PSF");
    let half = format!("{dir}/half");
    write(&format!("{half}/eboot.bin"), b"\x7FELF");
    for folder in [&no_modules, &half] {
        assert!(!is_game_folder(folder), "{folder}");
        assert!(valid_source(folder).unwrap_err().contains("game folder"));
    }
}

#[test]
fn a_new_entry_builds_beside_its_source() {
    let (_t, dir) = tmp();
    let source = format!("{dir}/Tetris Forever [PPSA25646].pkg");
    write(&source, b"\x7FFIH");
    assert_eq!(title_for_source(&source), "Tetris Forever");
    let mut g = game_from_source(&source, "");
    assert_eq!(g.output_name, "Tetris Forever");
    // macOS builds into the `games/` root (no `psxrs` level); elsewhere beside the source
    #[cfg(target_os = "macos")]
    {
        let root = crate::model::build_layout::games_root();
        assert_eq!(g.build_dir, format!("{root}/Tetris Forever"));
        let elsewhere = game_from_source(&source, &format!("{dir}/Builds"));
        assert_eq!(elsewhere.build_dir, format!("{dir}/Builds/Tetris Forever"));
    }
    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(g.build_dir, format!("{dir}/psxrs/Tetris Forever"));
        let elsewhere = game_from_source(&source, &format!("{dir}/Builds"));
        assert_eq!(
            elsewhere.build_dir,
            format!("{dir}/Builds/psxrs/Tetris Forever")
        );
    }
    retitle(&mut g, "  ", "");
    assert_eq!(g.title, "Tetris Forever");
    retitle(&mut g, "TETRIS\u{ae} FOREVER", "");
    assert_eq!(
        (g.title.as_str(), g.output_name.as_str()),
        ("TETRIS\u{ae} FOREVER", "TETRIS FOREVER")
    );
    #[cfg(target_os = "macos")]
    assert_eq!(
        g.build_dir,
        format!(
            "{}/TETRIS FOREVER",
            crate::model::build_layout::games_root()
        )
    );
    #[cfg(not(target_os = "macos"))]
    assert_eq!(g.build_dir, format!("{dir}/psxrs/TETRIS FOREVER"));
}
