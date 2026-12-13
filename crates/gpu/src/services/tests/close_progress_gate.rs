#![allow(clippy::expect_used)]
use super::*;
use std::sync::{Arc, mpsc};

#[test]
fn held_presenter_and_blocked_detach_have_distinct_observable_boundaries() {
    let gate = Arc::new(CloseGate::new(7));
    let active = gate.enter().expect("acquired");
    let bits = Arc::new(AtomicU64::new(0));
    let read = |stage: Stage| bits.load(Ordering::Relaxed) & (1 << stage as u8) != 0;
    let (started, entered) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let wait = Duration::from_secs(3);
    let closing = Arc::clone(&gate);
    let observed = Arc::clone(&bits);
    let worker = std::thread::spawn(move || {
        closing.close_observed(Progress(Some(&observed)), |value| {
            started.send(*value).expect("started");
            blocked.recv_timeout(wait).expect("bounded release");
            Err(Error::Driver("detach failed".into()))
        })
    });
    let start = Instant::now();
    while !read(Stage::Draining) {
        assert!(start.elapsed() < wait);
        std::thread::yield_now();
    }
    assert!(read(Stage::GateClosed));
    assert!(!read(Stage::Acquired));
    assert!(gate.enter().is_err());
    drop(active);
    assert_eq!(entered.recv_timeout(wait).expect("entered"), 7);
    assert!(read(Stage::Acquired));
    assert!(!read(Stage::Detached) && !read(Stage::DetachError));
    release.send(()).expect("release");
    let failed = worker.join().expect("worker");
    assert!(matches!(failed, Err(Error::Driver(s)) if s == "detach failed"));
    assert!(read(Stage::DetachError));
    assert!(!read(Stage::Detached) && !read(Stage::DrainError));
}

#[test]
fn poisoned_gate_reports_drain_error_without_attempting_detach() {
    let gate = Arc::new(CloseGate::new(()));
    let other = Arc::clone(&gate);
    let poisoned = std::thread::spawn(move || {
        let _held = other.enter().expect("held");
        panic!("injected");
    });
    assert!(poisoned.join().is_err());
    let bits = AtomicU64::new(0);
    let result = gate.close_observed(Progress(Some(&bits)), |_| panic!("unexpected detach"));
    assert!(matches!(result, Err(Error::Driver(_))));
    let expected = [Stage::GateClosed, Stage::Draining, Stage::DrainError]
        .into_iter()
        .fold(0, |bits, stage| bits | (1 << stage as u8));
    assert_eq!(bits.load(Ordering::Relaxed), expected);
}
