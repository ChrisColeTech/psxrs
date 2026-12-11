#![allow(clippy::expect_used)]

use std::process::Command;

#[cfg(windows)]
mod fixtures;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
}

#[cfg(windows)]
fn source_root() -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-cli-bringup-{}", std::process::id()));
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(root.join("app0")).expect("app0");
    std::fs::create_dir_all(root.join("source/sce_module")).expect("source");
    std::fs::create_dir_all(&sys).expect("sys");
    std::fs::write(root.join("source/eboot.bin"), fixtures::census_elf()).expect("eboot");
    std::fs::write(sys.join("icon0.png"), b"png").expect("icon");
    std::fs::write(
        sys.join("param.json"),
        br#"{"titleId":"PPSA00001","contentId":"UP0000-PPSA00001_00-0000000000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Bringup Fixture"}}}"#,
    )
    .expect("param");
    root
}

// Windows-only until M5a: the census verb reads the Windows save folder (docs/13 §4.6).
#[cfg(windows)]
#[test]
fn bringup_diff_prints_census_counts_and_the_registry_inventory() {
    let root = source_root();
    let output = binary().arg("bringup").arg(&root).output().expect("spawn");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    assert!(stdout.contains("title id: PPSA00001"), "{stdout}");
    assert!(stdout.contains("unresolved imports: 0"), "{stdout}");
    let implemented = stdout
        .lines()
        .find_map(|line| line.strip_prefix("implemented functions: "))
        .and_then(|value| value.parse::<usize>().ok());
    assert!(implemented.is_some_and(|count| count > 0), "{stdout}");
    assert!(stdout.contains("missing imports: 0"), "{stdout}");
    assert!(
        stdout.contains("unresolved library:nid pairs: 0"),
        "{stdout}"
    );
    assert!(stdout.contains("covered imports: 0"), "{stdout}");
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn bringup_names_a_missing_source_and_exits_failed() {
    let missing = std::env::temp_dir().join("psxrs-no-such-bringup-source.pkg");
    let output = binary()
        .arg("bringup")
        .arg(&missing)
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("stderr");
    assert!(
        stderr.contains(&missing.display().to_string()),
        "the error names the file: {stderr}"
    );
}
