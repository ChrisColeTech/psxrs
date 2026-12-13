#![allow(clippy::expect_used)]
use super::{Arc, Closing, Progress, Stage};
use crate::cli::lift_run::graphics;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

#[test]
fn stalled_stop_callback_is_after_worker_start_but_before_queue_stop() {
    let mut device = graphics::create(None);
    let progress = Progress::fixture(Arc::get_mut(&mut device).expect("only owner"));
    let (start, entered) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let blocked = Mutex::new(blocked);
    let wait = Duration::from_secs(3);
    device.stop_on_close(Box::new(move || {
        start.send(()).expect("starting");
        blocked
            .lock()
            .expect("lock")
            .recv_timeout(wait)
            .expect("bounded release");
    }));
    let mut close = Closing::default();
    close.begin(Some(Arc::clone(&device)));
    entered.recv_timeout(wait).expect("worker entered");
    assert!(progress.reached(Stage::Worker));
    assert!(progress.reached(Stage::StopCallback));
    assert!(!progress.reached(Stage::CallbackReturned));
    assert!(!progress.reached(Stage::QueueStop));
    assert!(!close.ready().expect("not yet"));
    assert_eq!(close.waiting_on(), "presentation close worker");
    release.send(()).expect("release");
    let before = Instant::now();
    while !close.ready().expect("close") {
        assert!(before.elapsed() < wait);
        std::thread::yield_now();
    }
    for stage in [
        Stage::CallbackReturned,
        Stage::Published,
        Stage::NoThread,
        Stage::QueueReturned,
        Stage::NoHost,
        Stage::Success,
        Stage::Joined,
    ] {
        assert!(progress.reached(stage));
    }
    assert!(!progress.reached(Stage::Host));
    assert_eq!(Arc::strong_count(&device), 1);
}
