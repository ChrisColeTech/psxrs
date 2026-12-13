#![allow(clippy::expect_used)]
use super::*;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const BOUND: Duration = Duration::from_secs(3);

fn observed() -> (Arc<CommandThread>, Words) {
    let words = Words::default();
    let queue = CommandThread::with_close_progress(Arc::clone(&words)).expect("worker");
    (Arc::new(queue), words)
}

fn joining(queue: &Arc<CommandThread>, words: &Words) -> std::thread::JoinHandle<()> {
    let stop = Arc::clone(queue);
    let handle = std::thread::spawn(move || stop.stop());
    let start = Instant::now();
    while words[3].load(Relaxed) & (1 << Stop::Joining as u8) == 0 {
        assert!(start.elapsed() < BOUND);
        std::thread::yield_now();
    }
    assert!(!handle.is_finished());
    handle
}

#[test]
fn discarded_tail_does_not_complete_the_running_frame() {
    let (queue, words) = observed();
    let (started, entered) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    queue
        .push_frame(Box::new(move || {
            started.send(()).expect("started");
            blocked.recv_timeout(BOUND).expect("bounded release");
            Ok(())
        }))
        .expect("frame");
    entered.recv_timeout(BOUND).expect("entered");
    let (dropped, check) = mpsc::channel::<()>();
    queue
        .push(Box::new(move || {
            dropped.send(()).expect("tail ran");
            Ok(())
        }))
        .expect("tail");
    let handle = joining(&queue, &words);
    assert!(matches!(
        check.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    assert_eq!(words[0].load(Relaxed), 2);
    assert_eq!(words[1].load(Relaxed), 0x111);
    assert_eq!(words[2].load(Relaxed), 0);
    release.send(()).expect("release");
    handle.join().expect("joined");
    assert_eq!(words[2].load(Relaxed), 0x110);
    assert_ne!(words[3].load(Relaxed) & (1 << Stop::Joined as u8), 0);
}

#[test]
fn selected_idle_is_not_a_stuck_job_and_its_failure_survives_stop() {
    let (queue, words) = observed();
    let (started, entered) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let blocked = std::sync::Mutex::new(blocked);
    queue.on_idle(Box::new(move || {
        started.send(()).expect("started");
        blocked
            .lock()
            .expect("lock")
            .recv_timeout(BOUND)
            .expect("release");
        Err(RegistryError::new("injected", "idle", "fault"))
    }));
    queue.push(Box::new(|| Ok(()))).expect("job");
    entered.recv_timeout(BOUND).expect("entered");
    let handle = joining(&queue, &words);
    assert_eq!(words[1].load(Relaxed), 0x123);
    assert_eq!(words[2].load(Relaxed), 0);
    release.send(()).expect("release");
    handle.join().expect("joined");
    assert_eq!(words[2].load(Relaxed), 0x160);
    assert_eq!(queue.drain().expect_err("first error").kind, "injected");
}

#[test]
fn saturated_identity_is_reserved_and_unobserved_queue_still_runs() {
    let words = Words::default();
    let enabled = Activity(Some(Arc::clone(&words)));
    let _ = enabled.start(u64::MAX, false);
    assert_eq!(words[1].load(Relaxed) >> 8, u64::MAX >> 8);
    let queue = CommandThread::new().expect("worker");
    assert!(queue.shared.activity.0.is_none());
    let (send, recv) = mpsc::channel();
    queue
        .push(Box::new(move || {
            send.send(42).expect("send");
            Ok(())
        }))
        .expect("push");
    assert_eq!(recv.recv_timeout(BOUND).expect("done"), 42);
    queue.stop();
}
