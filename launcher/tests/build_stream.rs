//! A build through the fake engine (its own test binary: the fake's behaviour is set by environment
//! variables): 10,000 lines stream and the build finishes; a cancel ends the build and the process
//! it started; a failed build says psxrs-build's reason.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use psxrs_launcher::flows::Outcome;
use psxrs_launcher::model::game::Game;
use psxrs_launcher::services::build_facts;
use std::time::{Duration, Instant};

fn unbuilt(dir: &str) -> Game {
    Game {
        id: "t".into(),
        title: "Tetris".into(),
        output_name: "Tetris".into(),
        build_dir: format!("{dir}/builds/psxrs/Tetris"),
        source: package(&format!("{dir}/games"), "Tetris"),
        ..Game::default()
    }
}

/// How many fake engines run (listed, never ended, by image name). On Linux every process whose
/// executable is the fake counts.
fn fake_processes() -> usize {
    let name = std::path::Path::new(FAKE)
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    if !cfg!(windows) {
        let want = std::fs::canonicalize(FAKE).ok();
        let Ok(procs) = std::fs::read_dir("/proc") else {
            return 0;
        };
        return procs
            .flatten()
            .filter(|e| std::fs::read_link(e.path().join("exe")).ok() == want)
            .count();
    }
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {name}.exe"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.to_lowercase().starts_with(&name))
        .count()
}

#[test]
fn builds_stream_and_cancel_kills_the_tree() {
    // SAFETY: this test binary has one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("FAKE_LINES", "10000") };
    let (_t, dir) = tmp();
    let mut app = app_with(&dir, vec![unbuilt(&dir)]);
    app.start_build();
    assert!(app.lib.games[0].build_incomplete);
    let start = Instant::now();
    settle(&mut app);
    assert!(start.elapsed() < Duration::from_secs(20));
    assert_eq!(app.outcomes, vec![Outcome::Smoke(true)]);
    let g = &app.lib.games[0];
    assert!(build_facts::has_build(g) && !g.build_incomplete && g.last_built.is_some());
    assert_eq!(app.console.title, "Build output — complete");
    assert!(app.console.lines.iter().any(|l| l == "compile unit 9999"));
    assert!(
        !app.console.lines.iter().any(|l| l.starts_with('@')),
        "machine lines are not shown"
    );
    let log = read(&g.build_log());
    assert!(log.starts_with("psxrs build · ") && log.contains("@progress\tcompile\t10000\t10000"));
    assert!(
        log.trim_end()
            .ends_with("Build complete. Your game is ready to play.")
    );

    // a failure: psxrs-build's reason under the exit code
    // SAFETY: as above.
    unsafe { std::env::set_var("FAKE_FAIL", "1") };
    let (_t1, dir1) = tmp();
    let mut app = app_with(&dir1, vec![unbuilt(&dir1)]);
    app.start_build();
    settle(&mut app);
    assert_eq!(app.outcomes, vec![Outcome::Smoke(false)]);
    let said = app.console.lines.iter().any(|l| l == "failed on purpose");
    assert!(said, "{:?}", app.console.lines);
    assert!(app.lib.games[0].build_incomplete);

    // cancel: the build and the process it started end
    // SAFETY: as above.
    unsafe {
        std::env::remove_var("FAKE_FAIL");
        std::env::set_var("FAKE_LINES", "100000");
        std::env::set_var("FAKE_SLEEP_MS", "20");
        std::env::set_var("FAKE_CHILD", "1");
    }
    let (_t2, dir2) = tmp();
    let mut app = app_with(&dir2, vec![unbuilt(&dir2)]);
    app.start_build();
    // wait for the state, not a fixed sleep: a loaded runner starts the fake and its child late
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut running = 0;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
        app.tick();
        running = fake_processes();
        if app.progress.total > 0 && running >= 2 {
            break;
        }
    }
    assert!(app.progress.total > 0, "progress: {}", app.progress.total);
    assert!(running >= 2, "the build and its child run: {running}");
    app.stop();
    settle(&mut app);
    assert_eq!(app.outcomes, vec![Outcome::Smoke(false)]);
    let cancelled = app
        .console
        .lines
        .iter()
        .any(|l| l.contains("Build cancelled."));
    assert!(cancelled);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(fake_processes(), 0, "nothing of the build is left");
}
