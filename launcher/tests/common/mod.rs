//! Fixtures the integration tests share: a temporary folder, files, a built game, a launcher state
//! whose psxrs-build is the fake engine.
#![allow(dead_code)]
// fixtures fail loudly, as the tests that use them may (clippy.toml)
#![allow(clippy::unwrap_used)]

use psxrs_launcher::flows::App;
use psxrs_launcher::model::game::Game;
use psxrs_launcher::model::path_text::from_native;
use psxrs_launcher::services::jobs::noop;
use psxrs_launcher::services::toolchain::{self, Toolchain};
use serde_json::{Value, json};
use std::process::{Command, Output};
use std::time::Duration;

pub const FAKE: &str = env!("CARGO_BIN_EXE_fake-engine");
pub const PSXRS: &str = env!("CARGO_BIN_EXE_psxrs");

pub fn tmp() -> (tempfile::TempDir, String) {
    let t = tempfile::Builder::new()
        .prefix("psxrs launcher [test] ")
        .tempdir()
        .unwrap();
    let p = from_native(&t.path().to_string_lossy());
    (t, p)
}
/// The fake engine placed in `dir` as `name` (`old` beside it makes it one from before relink). On
/// Unix a hard link, never a copy: a copy is open for writing while it is written, a sibling
/// test's child forked in that moment keeps the descriptor until it execs, and running the copy
/// then fails with ETXTBSY. One placed there before is replaced.
pub fn fake_as(dir: &str, name: &str) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let exe = format!("{dir}/{name}{}", std::env::consts::EXE_SUFFIX);
    #[cfg(unix)]
    {
        let _ = std::fs::remove_file(&exe);
        std::fs::hard_link(FAKE, &exe).unwrap();
    }
    #[cfg(not(unix))]
    std::fs::copy(FAKE, &exe).unwrap();
    exe
}
pub fn write(path: &str, bytes: &[u8]) {
    std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}
/// a 4x4 PNG, as a package's icon0.png is
pub fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 90, 200, 255]))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}
pub fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}
/// A package psxrs-build reads (its magic), with an icon beside it the fake's `info` copies.
pub fn package(dir: &str, name: &str) -> String {
    let source = format!("{dir}/{name}.pkg");
    write(&source, b"\x7FCNT\0\0\0\0");
    write(&format!("{source}.png"), &png());
    source
}
/// A built game: the player, the lifted image and the manifest; its package beside the build.
pub fn built_game(dir: &str) -> Game {
    let source = package(dir, "Tetris");
    let g = Game {
        id: "g".into(),
        title: "Tetris".into(),
        output_name: "Tetris".into(),
        build_dir: format!("{dir}/psxrs/Tetris"),
        built_source: source.clone(),
        source,
        title_id: "CUSA00001".into(),
        ..Game::default()
    };
    write(&g.executable(), b"fixture");
    write(
        &format!(
            "{}/{}",
            g.data_dir(),
            psxrs_launcher::constants::engine::PSXRS_IMAGE
        ),
        b"fake image",
    );
    write(&format!("{}/manifest.json", g.data_dir()), b"{}");
    g
}
/// The fake engine checked as psxrs-build (found, its doctor and contract asked).
pub fn fake_tools() -> Toolchain {
    toolchain::check(FAKE, Duration::from_secs(10))
}
/// A launcher state over `dir/library.json` holding `games`, its psxrs-build the fake engine.
pub fn app_with(dir: &str, games: Vec<Game>) -> App {
    let mut app = App::new(&format!("{dir}/library.json"), false, noop());
    app.interactive = false;
    app.open();
    app.lib.games = games;
    app.tools = fake_tools();
    app.tools_checked = true;
    app.refresh_facts();
    if let Some(g) = app.lib.games.first() {
        app.selected = g.id.clone();
    }
    app
}
pub fn settle(app: &mut App) {
    assert!(
        app.wait_idle(Duration::from_secs(30)),
        "the engine run did not end"
    );
}

/// Runs psxrs with its own data folder: never the owner's.
pub fn psxrs(data: &str, args: &[&str]) -> Output {
    Command::new(PSXRS)
        .args(args)
        .env("PSXRS_DATA_DIR", data)
        .env_remove("PSXRS_BUILD")
        .output()
        .unwrap()
}

pub fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

pub fn library(path: &str) -> Value {
    serde_json::from_str(&read(path)).unwrap()
}

/// A library holding one built game "Tetris", its psxrs-build the fake engine.
pub fn fixture(dir: &str) -> String {
    let g = built_game(dir);
    let lib = format!("{dir}/library.json");
    let entry = json!({"id": "g", "title": "Tetris", "source": g.source,
        "builtSource": g.source, "buildDir": g.build_dir, "outputName": "Tetris",
        "titleId": "CUSA00001"});
    let doc = json!({"schema": 1, "games": [entry], "psxrsBuild": FAKE});
    write(&lib, doc.to_string().as_bytes());
    lib
}
