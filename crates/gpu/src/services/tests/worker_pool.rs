use std::sync::mpsc;
use std::time::Duration;

use super::*;

#[test]
fn every_job_runs() {
    let pool = WorkerPool::new(4, "test-pool");
    let (sent, received) = mpsc::channel();
    for index in 0..32 {
        let sent = sent.clone();
        pool.submit(index % 2 == 0, move || sent.send(index).unwrap());
    }
    let mut done: Vec<i32> = (0..32).map(|_| received.recv().unwrap()).collect();
    done.sort();
    assert_eq!(done, (0..32).collect::<Vec<_>>());
}

#[test]
fn a_soon_job_goes_before_later_ones() {
    let pool = WorkerPool::new(1, "test-pool");
    let (hold, held) = mpsc::channel::<()>();
    let (sent, received) = mpsc::channel();
    // The one worker waits here, once it has started, while the rest are queued.
    let (started, starting) = mpsc::channel();
    pool.submit(false, move || {
        started.send(()).unwrap();
        held.recv().unwrap();
    });
    starting.recv().unwrap();
    for name in ["later 1", "later 2"] {
        let sent = sent.clone();
        pool.submit(false, move || sent.send(name).unwrap());
    }
    pool.submit(true, move || sent.send("soon").unwrap());
    assert_eq!(pool.waiting(), 3);
    hold.send(()).unwrap();
    let order: Vec<_> = (0..3).map(|_| received.recv().unwrap()).collect();
    assert_eq!(order, ["soon", "later 1", "later 2"]);
}

#[test]
fn dropping_the_pool_drops_jobs_not_started() {
    let pool = WorkerPool::new(1, "test-pool");
    let (sent, received) = mpsc::channel();
    let first = sent.clone();
    pool.submit(false, move || {
        std::thread::sleep(Duration::from_millis(30));
        first.send(1).unwrap();
    });
    while pool.waiting() > 0 {
        std::thread::yield_now();
    }
    pool.submit(false, move || sent.send(2).unwrap());
    drop(pool);
    assert_eq!(received.recv().unwrap(), 1);
    assert!(received.recv().is_err(), "a queued job ran after the drop");
}
