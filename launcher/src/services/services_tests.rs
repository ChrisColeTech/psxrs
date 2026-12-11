//! Fixtures the services' tests share; a build's files, its deletion, its saves.

use super::build_facts::{facts, has_build, save_dir};
use super::build_folder::delete_build;
use crate::constants::engine as e;
use crate::model::game::Game;
use crate::model::path_text::from_native;

pub fn tmp() -> (tempfile::TempDir, String) {
    let t = tempfile::tempdir().unwrap();
    let p = from_native(&t.path().to_string_lossy());
    (t, p)
}
pub fn write(path: &str, bytes: &[u8]) {
    std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}
/// A built game on disk (docs/03 §4): the player, and the lifted image and manifest in
/// `<name>_data`; its package beside the build folder.
pub fn built_game(dir: &str) -> Game {
    let g = Game {
        id: "g".into(),
        title: "Tetris".into(),
        output_name: "Tetris".into(),
        build_dir: format!("{dir}/psxrs/Tetris"),
        source: format!("{dir}/Tetris.pkg"),
        built_source: format!("{dir}/Tetris.pkg"),
        title_id: "PPSA25646".into(),
        ..Game::default()
    };
    write(&g.executable(), b"fixture");
    write(&format!("{}/{}", g.data_dir(), e::PSXRS_IMAGE), b"image");
    write(&format!("{}/manifest.json", g.data_dir()), b"{}");
    write(&g.source, b"\x7FFIH");
    g
}

/// `--record`'s writer: every frame sent is a numbered PNG of its size, listed in order with
/// its unix time once the recording ends.
#[test]
fn a_recording_writes_numbered_frames_and_their_times() {
    use super::frame_record::{Frame, FrameRecord};
    let (_t, dir) = tmp();
    let folder = format!("{dir}/rec");
    let record = FrameRecord::start(&folder).unwrap();
    let sink = record.sink().unwrap();
    for (i, unix) in [1795809000.25, 1795809000.5].into_iter().enumerate() {
        let rgba = vec![i as u8 * 100; 4 * 3 * 2];
        sink.send(Frame {
            size: (3, 2),
            rgba,
            unix,
        })
        .unwrap();
    }
    drop(sink);
    drop(record);
    let times = std::fs::read_to_string(format!("{folder}/frames.times")).unwrap();
    assert_eq!(times, "00000\t1795809000.250\n00001\t1795809000.500\n");
    let second = image::open(format!("{folder}/00001.png"))
        .unwrap()
        .to_rgba8();
    assert_eq!(
        (second.width(), second.height(), second.get_pixel(2, 1)[0]),
        (3, 2, 100)
    );
}

/// A build counts with every file there, made from this source, and finished; the source may be
/// gone (the build plays without it).
#[test]
fn a_build_needs_its_player_image_and_manifest() {
    let (_t, dir) = tmp();
    let g = built_game(&dir);
    assert!(has_build(&g));
    let f = facts(&g);
    assert!(f.has_build && f.source_available && f.playable());
    for missing in [e::PSXRS_IMAGE, "manifest.json"] {
        let path = format!("{}/{missing}", g.data_dir());
        std::fs::rename(&path, format!("{path}.aside")).unwrap();
        assert!(!has_build(&g), "{missing}");
        std::fs::rename(format!("{path}.aside"), &path).unwrap();
    }
    let other = Game {
        built_source: format!("{dir}/Other.pkg"),
        ..g.clone()
    };
    assert!(!has_build(&other));
    let unfinished = Game {
        build_incomplete: true,
        ..g.clone()
    };
    assert!(!has_build(&unfinished));
    std::fs::remove_file(&g.source).unwrap();
    assert!(has_build(&g) && !facts(&g).source_available);
}

/// Delete removes the build folder and an emptied `psxrs` folder; never a folder that holds the
/// source or is not this game's build.
#[test]
fn delete_build_removes_only_the_build() {
    let (_t, dir) = tmp();
    let g = built_game(&dir);
    let inside = Game {
        source: format!("{}/Tetris.pkg", g.build_dir),
        ..g.clone()
    };
    assert!(delete_build(&inside).is_err());
    let stranger = Game {
        build_dir: format!("{dir}/elsewhere"),
        ..g.clone()
    };
    std::fs::create_dir_all(&stranger.build_dir).unwrap();
    assert!(delete_build(&stranger).is_err());
    assert!(std::path::Path::new(&stranger.build_dir).is_dir());
    delete_build(&g).unwrap();
    assert!(!std::path::Path::new(&format!("{dir}/psxrs")).exists());
    assert!(std::path::Path::new(&g.source).is_file());
}

/// The save folder is `<root>\<user>\<title id>`, the first user's that exists.
#[test]
fn the_save_folder_is_found_by_title_id() {
    let (_t, dir) = tmp();
    let g = built_game(&dir);
    let root = format!("{dir}/savedata");
    assert_eq!(save_dir(&g, &root), "");
    std::fs::create_dir_all(format!("{root}/10000000/CUSA00001")).unwrap();
    assert_eq!(save_dir(&g, &root), "");
    std::fs::create_dir_all(format!("{root}/10000000/PPSA25646")).unwrap();
    assert_eq!(save_dir(&g, &root), format!("{root}/10000000/PPSA25646"));
    let unknown = Game {
        title_id: String::new(),
        ..g
    };
    assert_eq!(save_dir(&unknown, &root), "");
}
