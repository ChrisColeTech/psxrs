//! The launcher contract (docs/03): `info --icon`, `doctor`, `build`'s contract form (`-o`,
//! `--machine`, flags in any order) and the player routing, through the real binary. No test opens
//! a window or runs a lift build.
#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
}

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-launcher-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("scratch");
    root
}

/// A dump-layout folder whose icon0.png holds `icon`.
fn folder(root: &Path, icon: &[u8]) {
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(root.join("app0")).expect("app0");
    std::fs::create_dir_all(root.join("source")).expect("source");
    std::fs::create_dir_all(&sys).expect("sce_sys");
    std::fs::write(root.join("source/eboot.bin"), b"self").expect("eboot");
    std::fs::write(sys.join("icon0.png"), icon).expect("icon");
    std::fs::write(
        sys.join("param.json"),
        br#"{"titleId":"PPSA00001","contentId":"UP0000-PPSA00001_00-0000000000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Test Game"}}}"#,
    )
    .expect("param");
}

#[test]
fn info_writes_the_icon_for_the_card() {
    let root = scratch("info");
    let game = root.join("game");
    folder(&game, b"\x89PNG icon bytes");
    let icon = root.join("card.png");
    let output = binary()
        .arg("info")
        .arg(&game)
        .arg("--icon")
        .arg(&icon)
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    assert!(stdout.contains("title id: PPSA00001") && stdout.contains("title: Test Game"));
    assert!(
        stdout.contains(&format!("icon: {}", icon.display())),
        "{stdout}"
    );
    assert_eq!(std::fs::read(&icon).expect("icon"), b"\x89PNG icon bytes");
    let bad = binary()
        .args(["info", "x", "--png", "y"])
        .output()
        .expect("spawn");
    assert_eq!(bad.status.code(), Some(2));
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn doctor_answers_in_check_lines() {
    let output = binary().arg("doctor").output().expect("spawn");
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    let lines: Vec<&str> = stdout.lines().collect();
    // The Vulkan driver check exists only where MoltenVK is the driver (docs/13 §4.6).
    let expected = if cfg!(windows) { 2 } else { 3 };
    assert_eq!(lines.len(), expected, "{stdout}");
    assert!(
        lines
            .iter()
            .all(|l| l.starts_with("ok   ") || l.starts_with("FAIL "))
    );
    let failed = lines.iter().any(|l| l.starts_with("FAIL "));
    assert_eq!(output.status.code(), Some(i32::from(failed)));
}

// Windows-only until M5a: `build` ties to the Windows toolchain (docs/13 §4.6).
#[cfg(windows)]
#[test]
fn build_takes_the_contract_form_and_ends_with_a_result_line() {
    let root = scratch("build");
    let outdir = root.join("out");
    let output = binary()
        .args(["build", "missing-source", "-o", "Game", "--outdir"])
        .arg(&outdir)
        .args(["--jobs", "2", "--machine"])
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    let last = stdout.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("@result\terror\t") && last.contains("missing-source"),
        "{stdout}"
    );
    // without --machine no result line; -o belongs to the lift backend; --outdir is required
    let plain = binary()
        .args(["build", "missing-source", "--outdir", "out"])
        .output()
        .expect("spawn");
    assert!(!String::from_utf8_lossy(&plain.stdout).contains("@result"));
    let native = binary()
        .args([
            "build",
            "s",
            "--backend",
            "native",
            "-o",
            "G",
            "--outdir",
            "o",
        ])
        .output()
        .expect("spawn");
    assert_eq!(native.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&native.stderr).contains("only the lift backend"));
    let no_outdir = binary()
        .args(["build", "s", "-o", "G"])
        .output()
        .expect("spawn");
    assert_eq!(no_outdir.status.code(), Some(2));
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn a_player_with_no_arguments_plays_its_folder_and_names_a_bad_package() {
    let root = scratch("player");
    let player = root.join("Game.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_psxrs-build"), &player).expect("copy");
    // no Game_data package beside it: psxrs-build under another name (usage, exit 2)
    let bare = Command::new(&player).output().expect("spawn");
    assert_eq!(bare.status.code(), Some(2));
    std::fs::create_dir_all(root.join("Game_data")).expect("package");
    std::fs::write(root.join("Game_data/manifest.json"), b"{}").expect("manifest");
    let output = Command::new(&player).output().expect("spawn");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("stderr");
    assert!(stderr.contains("manifest.json"), "{stderr}");
    let missing = binary()
        .arg("play")
        .arg(root.join("nowhere"))
        .output()
        .expect("spawn");
    assert_eq!(missing.status.code(), Some(1));
    std::fs::remove_dir_all(root).expect("remove");
}
