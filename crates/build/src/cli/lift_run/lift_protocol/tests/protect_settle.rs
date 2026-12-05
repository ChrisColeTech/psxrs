use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use os::RegistryError;

use super::{Settle, settle};

/// Without a GPU that queues work there is nothing to wait for.
#[test]
fn without_a_hook_nothing_is_waited_for() {
    assert!(settle(&OnceLock::new()).is_ok());
}

/// With one, each `UNMAP` or `PROTECT` waits once for the queued work, and a failed wait fails
/// the change instead of letting memory go under a queued draw.
#[test]
fn the_hook_runs_and_its_failure_stops_the_change() {
    let calls = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&calls);
    let hook: OnceLock<Settle> = OnceLock::new();
    let _ = hook.set(Box::new(move || {
        counted.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }));
    assert!(settle(&hook).is_ok());
    assert!(settle(&hook).is_ok());
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let failing: OnceLock<Settle> = OnceLock::new();
    let _ = failing.set(Box::new(|| {
        Err(RegistryError::new("gpu", "command queue", "stopped"))
    }));
    let error = settle(&failing).expect_err("the wait failed").to_string();
    assert!(error.contains("stopped"));
}
