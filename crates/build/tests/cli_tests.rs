use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
}

#[test]
fn no_arguments_prints_usage_and_exits_bad_arguments() {
    let output = binary().output().expect("spawn psxrs-build");
    assert_eq!(output.status.code(), Some(2));
    let usage = String::from_utf8(output.stderr).expect("usage is utf-8");
    assert!(usage.starts_with("usage: psxrs-build"));
    assert!(usage.contains("info <source>"));
}

#[test]
fn unknown_verb_names_itself_and_exits_bad_arguments() {
    let output = binary()
        .args(["frobnicate"])
        .output()
        .expect("spawn psxrs-build");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("stderr is utf-8");
    assert!(stderr.contains("unknown verb frobnicate"));
}

#[test]
fn p1_verbs_fail_honestly_until_the_p1_slice_lands() {
    for verb in ["info", "show"] {
        let output = binary()
            .args([verb, "some-source"])
            .output()
            .expect("spawn psxrs-build");
        assert_eq!(
            output.status.code(),
            Some(1),
            "verb {verb} must fail with exit 1"
        );
        let stderr = String::from_utf8(output.stderr).expect("stderr is utf-8");
        assert!(
            stderr.contains("not in this build yet"),
            "verb {verb} says why"
        );
    }
}

#[test]
fn info_without_a_source_is_a_bad_invocation() {
    let output = binary().args(["info"]).output().expect("spawn psxrs-build");
    assert_eq!(output.status.code(), Some(2));
}
