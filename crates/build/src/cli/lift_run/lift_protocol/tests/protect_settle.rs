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

/// The AMM engine's unmap goes to the runner without waiting for the GPU queue (it runs beside
/// it on the console; waiting cost GTA VI a frame per unmap), while a guest thread's unmap and
/// every protect still wait once before their request.
#[cfg(windows)]
#[test]
fn only_the_amm_engines_unmaps_skip_the_gpu_wait() {
    use os::GuestMapper;

    let (access, requests) = super::super::guest_access::tests::answering();
    let calls = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&calls);
    let _ = access.settle.set(Box::new(move || {
        counted.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }));
    GuestMapper::unmap(&access, 0x10_0000, 0x4000).expect("the AMM's unmap");
    assert_eq!(
        calls.load(Ordering::Relaxed),
        0,
        "the AMM's unmap waited for the GPU"
    );
    super::unmap((&access.channel, 7), &access, (0x20_0000, 0x4000)).expect("a thread's unmap");
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    GuestMapper::protect(&access, 0x30_0000, 0x4000, 0x3).expect("the AMM's protect");
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let sent = requests.lock().expect("requests").clone();
    assert_eq!(
        sent,
        [
            "0 UNMAP 100000 4000",
            "7 UNMAP 200000 4000",
            "0 PROTECT 300000 4000 3"
        ]
    );
}
