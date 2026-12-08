#![allow(clippy::expect_used)]

use std::process::Command;

fn build(extra: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
        .args([
            "build",
            "missing-source",
            "--backend",
            "lift",
            "--outdir",
            "out",
        ])
        .args(extra)
        .env_remove("PSXRS_JOBS")
        .output()
        .expect("spawn psxrs-build")
}

#[test]
fn jobs_must_be_a_whole_number_of_at_least_one() {
    for value in ["0", "-3", "many"] {
        let output = build(&["--jobs", value]);
        assert_eq!(output.status.code(), Some(2), "--jobs {value}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("--jobs takes a whole number"), "{stderr}");
    }
}

#[test]
fn unknown_and_valueless_options_are_refused() {
    let unknown = build(&["--fast", "yes"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unknown option --fast yes"));
    let valueless = build(&["--jobs"]);
    assert_eq!(valueless.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&valueless.stderr).contains("--jobs needs a value"));
    let priority = build(&["--priority", "high"]);
    assert_eq!(priority.status.code(), Some(2));
}

#[test]
fn the_environment_form_of_jobs_is_checked_too() {
    let output = Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
        .args([
            "build",
            "missing-source",
            "--backend",
            "lift",
            "--outdir",
            "out",
        ])
        .env("PSXRS_JOBS", "0")
        .output()
        .expect("spawn psxrs-build");
    assert_eq!(output.status.code(), Some(2));
}

// Windows-only until M5a: `build` ties to the Windows toolchain (docs/13 §4.6).
#[cfg(windows)]
#[test]
fn valid_options_reach_the_build_and_fail_on_the_missing_source_by_name() {
    let output = build(&["--jobs", "2", "--priority", "normal"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("psxrs-build: "), "{stderr}");
    assert!(stderr.contains("missing-source"), "{stderr}");
}
