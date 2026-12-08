#![cfg(windows)]
//! The real `psxrs-build lift-run` and its guest end together, whichever of them is ended. The
//! guest (`guests/outliving.rs`) goes on when its input ends, as a lifted game does.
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
fn guest_ended(root: &Path) -> bool {
    within(|| std::fs::remove_file(root.join("lift-image.exe")).ok()).is_some()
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
    assert!(std::fs::remove_file(root.join("lift-image.exe")).is_err());
    run.kill().expect("end lift-run");
    run.wait().expect("lift-run's end");
    assert!(guest_ended(&root), "the guest outlived lift-run");
    std::fs::remove_dir_all(&root).expect("remove the package");

    // The other way round: the guest ends itself, without a word to lift-run. Nothing here ends
    // a process by its ID: that could be another process's by then.
    let root = package("guest");
    let mut run = start(&root);
    assert!(std::fs::remove_file(root.join("lift-image.exe")).is_err());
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
