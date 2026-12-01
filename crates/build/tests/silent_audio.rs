//! `--silent-audio` through the real binary, up to the missing package: no game, no window.
#![allow(clippy::expect_used)]

use std::process::Command;

/// The exit code and stderr of a run of a package that is not there.
fn run(arguments: &[&str]) -> (Option<i32>, String) {
    let missing = std::env::temp_dir().join("psxrs-no-such-package");
    let output = Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
        .args(arguments)
        .arg(missing)
        .output()
        .expect("spawn psxrs-build");
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), text)
}

#[test]
fn a_silent_run_says_so_first_and_a_normal_one_does_not() {
    let (code, text) = run(&["lift-run", "--silent-audio"]);
    assert_eq!(code, Some(1));
    assert!(
        text.starts_with("audio is silent: --silent-audio was given"),
        "{text}"
    );
    let (code, text) = run(&["lift-run"]);
    assert_eq!(code, Some(1));
    assert!(!text.contains("audio is silent"), "{text}");
}

#[test]
fn a_misspelt_switch_runs_nothing() {
    for verb in ["lift-run", "play"] {
        let (code, text) = run(&[verb, "--silent-adio"]);
        assert_eq!(code, Some(2), "{verb}");
        assert!(text.starts_with("usage: psxrs-build"), "{text}");
    }
}
