//! What the tests see of an untimed wait: how often a thread went to sleep and woke, and a pause
//! between its look at the stop flag and its sleep.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// Runs `body` as the test `name` (below `startup_sync::tests`) in a process of its own. On
/// Windows, waiters nobody notified return at times, by the thousand, while other threads use
/// condition variables of their own, as the tests beside this one do. That adds wake-ups to a
/// count, and wakes a waiter that missed its own (`evidence/speed1-unlock-cost-20261201.txt`
/// shows it with the standard library alone).
pub(super) fn alone(name: &str, body: impl FnOnce()) {
    const ALONE: &str = "PSXRS_TEST_ALONE";
    if std::env::var_os(ALONE).is_some() {
        return body();
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("startup_sync::tests::{name}")])
        .args(["--nocapture", "--test-threads=1"])
        .env(ALONE, "1")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("1 passed"), "{text}");
}

/// Both counts change under the state lock.
#[derive(Default)]
pub(crate) struct Probe {
    pub(super) sleeps: AtomicU64,
    pub(super) wakes: AtomicU64,
    /// Where the thread that fell asleep last did so. A count of sleeps cannot say that: a
    /// waiter that nobody notified wakes at times, and sleeps again where it was.
    pub(super) last: AtomicUsize,
    /// The next sleeper says that it is here, then waits to be let go, at most ten seconds.
    pub(super) pause: Mutex<Option<(Sender<()>, Receiver<()>)>>,
}

impl Probe {
    pub(crate) fn sleeping(&self, wake: &Condvar) {
        if let Some((here, go)) = self.pause.lock().unwrap().take() {
            here.send(()).unwrap();
            let _ = go.recv_timeout(Duration::from_secs(10));
        }
        self.last
            .store(std::ptr::from_ref(wake).addr(), Ordering::SeqCst);
        self.sleeps.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn woke(&self) {
        self.wakes.fetch_add(1, Ordering::SeqCst);
    }
}
