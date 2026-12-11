//! `relink`'s arguments, exit codes and lines (docs/03), through the real binary. The relinks
//! themselves are tested in `src/lift/tests/relink.rs`.
#![allow(clippy::expect_used)]

use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
        .args(arguments)
        .output()
        .expect("psxrs-build")
}

#[test]
fn bad_arguments_exit_2_and_say_why() {
    for (arguments, reason) in [
        (vec!["relink"], "relink needs --outdir <dir>"),
        (vec!["relink", "--outdir"], "--outdir needs a value"),
        (
            vec!["relink", "--outdir", "x", "--jobs", "2"],
            "unknown option --jobs 2",
        ),
    ] {
        let output = run(&arguments);
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(2), "{errors}");
        assert!(errors.contains(reason), "{errors}");
    }
}

// Windows-only until M5a: `relink` ties to the Windows toolchain (docs/13 §4.6).
#[cfg(windows)]
#[test]
fn a_build_that_is_not_there_fails_by_name_and_makes_nothing() {
    let outdir = std::env::temp_dir().join(format!("psxrs-no-build-{}", std::process::id()));
    let folder = outdir.display().to_string();
    let output = run(&["relink", "--outdir", &folder, "-o", "Game", "--machine"]);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let last = text.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("@result\terror\tCannot relink Game: "),
        "{text}"
    );
    assert!(
        last.contains("Game_data") && last.contains("manifest.json"),
        "{text}"
    );
    assert!(!outdir.exists());
    let plain = run(&["relink", "--outdir", &folder]);
    assert_eq!(plain.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&plain.stdout).contains("@result"));
}

/// The launcher offers Relink host when this line is there.
#[test]
fn the_contract_lists_the_verb() {
    let text = String::from_utf8_lossy(&run(&["contract"]).stdout).into_owned();
    assert!(text.lines().any(|line| line.starts_with("relink ")));
}
