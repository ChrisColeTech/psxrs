//! Replacing files all together or not at all, and a file that a running program uses.

use super::*;

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-replace-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    root
}

fn names(root: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(root).expect("list");
    let names = entries.map(|entry| entry.expect("entry").file_name());
    let mut names: Vec<_> = names.map(|n| n.to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

// Windows-only until M5a: a held file refuses reads only under Windows file sharing (docs/13 §4.6).
#[cfg(windows)]
#[test]
fn every_file_is_replaced_while_held_and_no_backup_stays() {
    let root = folder("all");
    let at = |name: &str| root.join(name);
    for (name, text) in [("a", "old a"), ("new-a", "new a"), ("new-b", "new b")] {
        std::fs::write(at(name), text).expect("write");
    }
    let held = hold(&[at("a"), at("b")]).expect("hold");
    assert!(std::fs::read(at("a")).is_err(), "no program can open it");
    swap(&[(at("new-a"), at("a")), (at("new-b"), at("b"))]).expect("swap");
    drop(held);
    assert_eq!(names(&root), ["a", "b"]);
    assert_eq!(std::fs::read(at("a")).expect("a"), b"new a");
    assert_eq!(std::fs::read(at("b")).expect("b"), b"new b");
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn a_failure_part_way_puts_every_file_back() {
    let root = folder("back");
    let at = |name: &str| root.join(name);
    for (name, text) in [
        ("a", "old a"),
        ("c", "old c"),
        ("new-a", "a"),
        ("new-b", "b"),
    ] {
        std::fs::write(at(name), text).expect("write");
    }
    let moves = [
        (at("new-a"), at("a")),
        // had no file before
        (at("new-b"), at("b")),
        // cannot be moved: it does not exist
        (at("new-c"), at("c")),
    ];
    let error = swap(&moves).expect_err("the third fails").0;
    assert!(error.starts_with(&at("c").display().to_string()), "{error}");
    assert_eq!(names(&root), ["a", "c"]);
    assert_eq!(std::fs::read(at("a")).expect("a"), b"old a");
    assert_eq!(std::fs::read(at("c")).expect("c"), b"old c");
    std::fs::remove_dir_all(root).expect("remove");
}

/// A running program's file can be renamed, so only `hold` notices it.
#[cfg(windows)]
#[test]
fn a_running_programs_file_is_named() {
    let root = folder("running");
    let program = root.join("Game.exe");
    let system = std::env::var("SystemRoot").expect("SystemRoot");
    std::fs::copy(Path::new(&system).join("System32/PING.EXE"), &program).expect("copy");
    let mut child = std::process::Command::new(&program)
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("start");
    let result = hold(std::slice::from_ref(&program));
    child.kill().expect("end the test's own process");
    child.wait().expect("it ended");
    let error = result.expect_err("in use").0;
    assert!(
        error.contains("Game.exe") && error.contains(words::IN_USE),
        "{error}"
    );
    hold(&[program]).expect("free again");
    std::fs::remove_dir_all(root).expect("remove");
}
