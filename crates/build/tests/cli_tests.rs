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
    assert!(usage.contains("list <source>"));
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
fn verbs_that_have_not_landed_refuse_by_name() {
    for verb in ["show", "contract"] {
        let mut command = binary();
        command.arg(verb);
        if verb == "show" {
            command.arg("some-source");
        }
        let output = command.output().expect("spawn psxrs-build");
        assert_eq!(
            output.status.code(),
            Some(1),
            "verb {verb} fails with exit 1"
        );
        let stderr = String::from_utf8(output.stderr).expect("stderr is utf-8");
        assert!(
            stderr.contains("not in this build yet"),
            "verb {verb} says why"
        );
    }
}

#[test]
fn info_and_list_without_a_source_are_bad_invocations() {
    for verb in ["info", "list"] {
        let output = binary().args([verb]).output().expect("spawn psxrs-build");
        assert_eq!(output.status.code(), Some(2));
    }
}

#[test]
fn info_names_a_missing_file_and_exits_failed() {
    let missing = std::env::temp_dir().join("psxrs-no-such-source.pkg");
    let output = binary()
        .args(["info"])
        .arg(&missing)
        .output()
        .expect("spawn psxrs-build");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("stderr is utf-8");
    assert!(
        stderr.contains(&missing.display().to_string()),
        "the error names the file: {stderr}"
    );
    assert!(stderr.contains("not a PlayStation source"), "got: {stderr}");
}

#[test]
fn list_names_a_missing_file_and_exits_failed() {
    let missing = std::env::temp_dir().join("psxrs-no-such-source.pkg");
    let output = binary()
        .args(["list"])
        .arg(&missing)
        .output()
        .expect("spawn psxrs-build");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("stderr is utf-8");
    assert!(stderr.contains("psxrs-build: "), "got: {stderr}");
}

#[test]
fn info_refuses_bytes_that_are_not_a_cnt_header() {
    let path = std::env::temp_dir().join("psxrs-not-a-pkg.bin");
    let mut bytes = vec![0u8; 0x1000];
    bytes[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    std::fs::write(&path, bytes).expect("writes");
    let output = binary().args(["info"]).arg(&path).output().expect("spawn");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("stderr is utf-8");
    assert!(
        stderr.contains(&missing_magic_line()),
        "the dispatcher names the file and the magic field: {stderr}"
    );
    let _ = std::fs::remove_file(&path);
}

fn missing_magic_line() -> String {
    "at 0x0, field magic: not a PlayStation source this build reads".to_string()
}
