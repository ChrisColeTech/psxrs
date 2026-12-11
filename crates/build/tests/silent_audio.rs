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

// Windows-only until M5b: it runs the two-process lift runner (docs/13 §5.1).
#[cfg(windows)]
#[test]
fn a_silent_run_says_so_first_and_a_normal_one_does_not() {
    let (code, text) = run(&["lift-run", "--silent-audio"]);
    assert_eq!(code, Some(1));
    assert!(
        text.starts_with("audio is silent: --silent-audio was given"),
        "{text}"
    );
    // a normal run is silent only on a machine without an audio output device, and says why
    let (code, text) = run(&["lift-run"]);
    assert_eq!(code, Some(1));
    let no_device = "audio is silent: this machine has no audio output device";
    let silent = text
        .lines()
        .filter(|line| line.starts_with("audio is silent"));
    assert!(
        silent.clone().all(|line| line.starts_with(no_device)),
        "{text}"
    );
    assert!(silent.count() <= 1, "{text}");
}

/// Without a folder, or with one that is not a full path, nothing starts and nothing is made.
#[test]
fn a_test_run_needs_a_folder_of_its_own() {
    for verb in ["lift-run", "play"] {
        let (code, text) = run(&[verb, "--test-run", ""]);
        assert_eq!(code, Some(2), "{verb}");
        assert!(
            text.contains("--test-run needs a folder of its own"),
            "{text}"
        );
        let (code, text) = run(&[verb, "--sound"]);
        assert_eq!(code, Some(2), "{verb}");
        assert!(text.contains("--sound is for a test run"), "{text}");
        let (code, _) = run(&[verb, "--test-run", "relative-run"]);
        assert_eq!(code, Some(1), "{verb}");
        assert!(!std::path::Path::new("relative-run").exists());
    }
}

#[test]
fn a_misspelt_switch_runs_nothing() {
    for verb in ["lift-run", "play"] {
        let (code, text) = run(&[verb, "--silent-adio"]);
        assert_eq!(code, Some(2), "{verb}");
        assert!(text.starts_with("usage: psxrs-build"), "{text}");
    }
}
