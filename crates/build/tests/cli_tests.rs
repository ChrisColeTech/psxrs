use std::process::Command;

mod fixtures;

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
fn build_requires_the_shared_backend_and_outdir_grammar() {
    let output = binary().arg("build").arg("source").output().expect("spawn");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--backend lift|native"));

    let output = binary()
        .args(["build", "source", "--backend", "other", "--outdir", "out"])
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(2));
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
fn contract_lists_the_launcher_verbs_without_a_version() {
    let output = binary().arg("contract").output().expect("spawn");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf-8");
    assert!(stdout.contains("docs/03-LAUNCHER-CONTRACT.md") && stdout.contains("--machine"));
}

#[test]
fn source_verbs_without_a_source_are_bad_invocations() {
    for verb in ["info", "list", "show", "census", "bringup", "play"] {
        let output = binary().args([verb]).output().expect("spawn psxrs-build");
        assert_eq!(output.status.code(), Some(2));
    }
}

#[test]
fn native_relink_requires_source_and_output() {
    for arguments in [vec!["native-relink"], vec!["native-relink", "source"]] {
        let output = binary()
            .args(arguments)
            .output()
            .expect("spawn psxrs-build");
        assert_eq!(output.status.code(), Some(2));
    }
}

#[test]
fn native_relink_names_backend_source_failures() {
    let missing = std::env::temp_dir().join("psxrs-no-such-native-source.pkg");
    let destination = std::env::temp_dir().join("psxrs-no-such-native-output");
    let output = binary()
        .arg("native-relink")
        .arg(&missing)
        .arg(destination)
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("stderr");
    assert!(stderr.contains(&missing.display().to_string()), "{stderr}");
}

#[test]
fn show_names_a_missing_source_and_exits_failed_without_opening_a_window() {
    let missing = std::env::temp_dir().join("psxrs-no-such-show-source.pkg");
    let output = binary().arg("show").arg(&missing).output().expect("spawn");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("stderr is utf-8");
    assert!(stderr.contains(&missing.display().to_string()), "{stderr}");
}

#[test]
fn info_process_probes_a_dump_layout_folder() {
    let root = std::env::temp_dir().join(format!("psxrs-cli-folder-{}", std::process::id()));
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(root.join("app0")).expect("app0");
    std::fs::create_dir_all(root.join("source")).expect("source");
    std::fs::create_dir_all(&sys).expect("sce_sys");
    std::fs::write(root.join("source/eboot.bin"), b"self").expect("eboot");
    std::fs::write(sys.join("icon0.png"), b"png").expect("icon");
    std::fs::write(
        sys.join("param.json"),
        br#"{"titleId":"PPSA00001","contentId":"UP0000-PPSA00001_00-0000000000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Test Game"}}}"#,
    )
    .expect("param");
    let output = binary().arg("info").arg(&root).output().expect("spawn");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    assert!(stdout.contains("title id: PPSA00001"), "{stdout}");
    assert!(stdout.contains("title: Test Game"), "{stdout}");
    std::fs::remove_dir_all(root).expect("remove");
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

#[test]
fn census_process_prints_stable_human_counts() {
    let root = std::env::temp_dir().join(format!("psxrs-cli-census-{}", std::process::id()));
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(root.join("app0")).expect("app0");
    std::fs::create_dir_all(root.join("source/sce_module")).expect("source");
    std::fs::create_dir_all(&sys).expect("sys");
    std::fs::write(root.join("source/eboot.bin"), fixtures::census_elf()).expect("eboot");
    std::fs::write(sys.join("icon0.png"), b"png").expect("icon");
    std::fs::write(
        sys.join("param.json"),
        br#"{"titleId":"PPSA00001","contentId":"UP0000-PPSA00001_00-0000000000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Census Fixture"}}}"#,
    )
    .expect("param");
    let output = binary().arg("census").arg(&root).output().expect("spawn");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    assert!(stdout.contains("console: PS5"), "{stdout}");
    assert!(stdout.contains("title id: PPSA00001"), "{stdout}");
    assert!(stdout.contains("executables: 1"), "{stdout}");
    assert!(stdout.contains("functions: 1"), "{stdout}");
    assert!(stdout.contains("instructions: 1"), "{stdout}");
    assert!(stdout.contains("unknown library ids: 0"), "{stdout}");
    if std::env::var_os("PSXRS_LIFT_PROBE").is_some() {
        let outdir = root.join("lift-output");
        let lift = binary()
            .arg("build")
            .arg(&root)
            .args(["--backend", "lift", "--outdir"])
            .arg(&outdir)
            .output()
            .expect("lift build");
        assert_eq!(
            lift.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&lift.stderr)
        );
        let stdout = String::from_utf8(lift.stdout).expect("lift stdout");
        assert!(stdout.contains("functions: 1"), "{stdout}");
        assert!(stdout.contains("instructions: 1"), "{stdout}");
        let unlifted = "unlifted jump targets: 0 (sites: 0)";
        assert!(stdout.contains(unlifted), "{stdout}");
        let run = Command::new(outdir.join("lift-image.exe"))
            .output()
            .expect("run lifted fixture");
        assert_eq!(
            run.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let first = std::fs::read_to_string(outdir.join("manifest.json")).expect("manifest");
        let first: serde_json::Value = serde_json::from_str(&first).expect("manifest json");
        let second = binary()
            .arg("build")
            .arg(&root)
            .args(["--backend", "lift", "--outdir"])
            .arg(&outdir)
            .output()
            .expect("cached build");
        assert_eq!(second.status.code(), Some(0));
        let cached = std::fs::read_to_string(outdir.join("manifest.json")).expect("manifest");
        let cached: serde_json::Value = serde_json::from_str(&cached).expect("manifest json");
        assert_eq!(cached["cache_hits"], cached["objects"]);
        assert_eq!(cached["cache_misses"], 0);
        assert_eq!(cached["output_sha256"], first["output_sha256"]);
        println!(
            "synthetic lift: objects={} hits={} misses={} bytes={} sha256={}",
            cached["objects"],
            cached["cache_hits"],
            cached["cache_misses"],
            cached["output_bytes"],
            cached["output_sha256"]
        );
    }
    std::fs::remove_dir_all(root).expect("remove");
}
