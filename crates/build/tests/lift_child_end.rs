#![cfg(any(windows, target_os = "macos"))]
//! The real `psxrs-build lift-run` and its guest end together, whichever of them is ended. The
//! guest (`guests/outliving.rs`; on macOS `guests/macos/outliving.c`, inside `lift-run`'s own
//! process) goes on when its input ends, as a lifted game does.
#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod lift_package;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Far more than either end needs, and less than the guest's own limit.
const LIMIT: Duration = Duration::from_secs(10);

/// Asks until there is an answer, or `LIMIT` is over.
fn within<T>(mut answer: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    while start.elapsed() < LIMIT {
        if let Some(found) = answer() {
            return Some(found);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

/// A run of the guest's package, once the guest is running.
fn start(root: &Path) -> Child {
    let mut run = Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
        .args(["lift-run".as_ref(), root.as_os_str()])
        .env("PSXRS_X5_CONTINUE", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("psxrs-build");
    let started = within(|| root.join("guest-started").exists().then_some(()));
    if started.is_none() {
        let _ = run.kill();
        let _ = run.wait();
    }
    started.expect("the guest started");
    run
}

/// Whether the guest has ended: Windows doesn't let a running program's file be removed.
#[cfg(windows)]
fn guest_ended(root: &Path) -> bool {
    within(|| std::fs::remove_file(root.join(lift_package::IMAGE)).ok()).is_some()
}

/// Whether the guest has ended: its count in `guest-alive` (every 20 ms) stands still.
#[cfg(target_os = "macos")]
fn guest_ended(root: &Path) -> bool {
    let count = || std::fs::read_to_string(root.join("guest-alive")).unwrap_or_default();
    let before = count();
    std::thread::sleep(Duration::from_millis(300));
    !before.is_empty() && count() == before
}

/// Whether the guest runs now: Windows keeps its file; on macOS it is `lift-run` itself, the
/// process id it wrote, and it is counting.
fn guest_running(root: &Path, run: &Child) -> bool {
    #[cfg(windows)]
    {
        let _ = run;
        std::fs::remove_file(root.join(lift_package::IMAGE)).is_err()
    }
    #[cfg(target_os = "macos")]
    {
        let id = std::fs::read_to_string(root.join("guest-started")).expect("guest-started");
        id == run.id().to_string() && within(|| (!guest_ended(root)).then_some(())).is_some()
    }
}

/// The package's folder, named for the test so that the two can run at the same time.
fn package(test: &str) -> PathBuf {
    let root = lift_package::package("outliving", &["zz-not-there"]);
    let own = root.with_extension(test);
    std::fs::rename(&root, &own).expect("the package's own folder");
    own
}

/// Both in one test: they would make the same package folder at the same time.
#[test]
fn lift_run_and_its_guest_end_together() {
    let root = package("host");
    let mut run = start(&root);
    assert!(guest_running(&root, &run));
    run.kill().expect("end lift-run");
    run.wait().expect("lift-run's end");
    assert!(guest_ended(&root), "the guest outlived lift-run");
    std::fs::remove_dir_all(&root).expect("remove the package");

    // The other way round: the guest ends itself, without a word to lift-run. Nothing here ends
    // a process by its ID: that could be another process's by then.
    let root = package("guest");
    let mut run = start(&root);
    assert!(guest_running(&root, &run));
    let asked = std::fs::write(root.join("guest-end"), "");
    let status = within(|| run.try_wait().expect("status"));
    if status.is_none() {
        let _ = run.kill();
        let _ = run.wait();
    }
    asked.expect("the guest was asked to end");
    assert_eq!(status.expect("lift-run went on").code(), Some(1));
    assert!(guest_ended(&root));
    std::fs::remove_dir_all(&root).expect("remove the package");
}
