#![allow(clippy::expect_used)]
use super::*;
use std::sync::mpsc;

const WAIT: Duration = Duration::from_secs(3);

fn snapshot(progress: &Progress) -> String {
    let mut file = Vec::new();
    let signals = progress.0.as_ref().expect("signals");
    publish(&mut file, signals, Instant::now(), 1, || panic!("overrun")).expect("snapshot");
    String::from_utf8(file).expect("text")
}

#[test]
fn observer_does_not_wait_on_the_closing_lock_or_create_a_host() {
    let mut graphics = super::super::create(None);
    let progress = Progress::fixture(Arc::get_mut(&mut graphics).expect("single"));
    let guard = graphics.closing.lock().expect("held");
    let worker = Arc::clone(&graphics);
    let (send, recv) = mpsc::channel();
    let thread = std::thread::spawn(move || send.send(worker.close_window()).expect("done"));
    let start = Instant::now();
    while !progress.reached(Stage::Publishing) {
        assert!(start.elapsed() < WAIT);
        std::thread::yield_now();
    }
    assert!(!progress.reached(Stage::Published));
    assert!(snapshot(&progress).contains("[0, 0, 0, 0]"));
    assert!(recv.try_recv().is_err());
    drop(guard);
    assert_eq!(recv.recv_timeout(WAIT).expect("closed"), Ok(()));
    thread.join().expect("joined");
    assert!(progress.reached(Stage::QueueReturned));
    assert!(progress.reached(Stage::NoHost));
    assert!(graphics.host.get().is_none());
}

#[test]
fn publisher_sees_live_command_and_failing_output_cannot_hold_it() {
    let progress = Progress(Some(Arc::default()));
    let queue = progress.command().expect("worker");
    let (send, entered) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    queue
        .push(Box::new(move || {
            send.send(()).expect("entered");
            blocked.recv_timeout(WAIT).expect("bounded release");
            Ok(())
        }))
        .expect("push");
    entered.recv_timeout(WAIT).expect("started");
    assert!(snapshot(&progress).contains("[1, 257, 0, 0]"));
    let signals = progress.0.as_ref().expect("signals");
    assert!(publish(&mut [0; 2][..], signals, Instant::now(), 2, || true).is_err());
    release.send(()).expect("release");
    queue.stop();
    assert!(snapshot(&progress).contains("[1, 262, 256, "));
}

#[test]
fn disabled_invalid_bounded_and_terminal_snapshots() {
    for path in [None, Some(PathBuf::from("relative"))] {
        let off = Progress::at(path);
        assert!(off.0.is_none());
        off.mark(Stage::Worker);
        assert!(!off.reached(Stage::Worker));
    }
    let progress = Progress(Some(Arc::default()));
    let mut bytes = Vec::new();
    let signals = progress.0.as_ref().expect("signals");
    publish(&mut bytes, signals, Instant::now(), 3, || true).expect("publish");
    let text = String::from_utf8(bytes).expect("text");
    assert_eq!(text.lines().count(), 5);
    assert!(text.ends_with("end saturated\n"));
    progress.mark(Stage::Joined);
    assert!(snapshot(&progress).ends_with("end joined\n"));
}

#[test]
fn publication_poison_is_not_a_successful_stop() {
    let mut graphics = super::super::create(None);
    let progress = Progress::fixture(Arc::get_mut(&mut graphics).expect("single"));
    let other = Arc::clone(&graphics);
    let worker = std::thread::spawn(move || {
        let _guard = other.closing.lock().expect("held");
        panic!("injected");
    });
    assert!(worker.join().is_err());
    assert!(graphics.close_window().is_err());
    assert!(progress.reached(Stage::PublishError));
    assert!(!progress.reached(Stage::Published));
    assert!(!progress.reached(Stage::QueueStop));
}
