#![allow(clippy::expect_used)]

//! The queue's lock (G37): uses of the queue from several threads at once run one at a time.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use ash::vk;

use super::Queue;

/// Sixteen threads each use the queue fifty times, with a pause inside each use. With the lock,
/// at most one use is ever inside; a version without it (each use's counting done outside a
/// lock) sees more.
#[test]
fn two_threads_using_the_queue_at_once_are_serialized() {
    let queue = Arc::new(Queue::new(vk::Queue::null(), false, false));
    let (inside, most) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let threads: Vec<_> = (0..16)
        .map(|_| {
            let (queue, inside, most) = (queue.clone(), inside.clone(), most.clone());
            std::thread::spawn(move || {
                for _ in 0..50 {
                    queue.with(|handle| {
                        assert_eq!(handle, vk::Queue::null(), "the queue it was made with");
                        let now = inside.fetch_add(1, Ordering::SeqCst) + 1;
                        most.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_micros(50));
                        inside.fetch_sub(1, Ordering::SeqCst);
                    });
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("a thread");
    }
    assert_eq!(most.load(Ordering::SeqCst), 1);
}

/// A use that panicked doesn't leave the queue unusable: the next use still runs, alone.
#[test]
fn a_use_that_panicked_does_not_lock_the_queue_for_good() {
    let queue = Arc::new(Queue::new(vk::Queue::null(), false, false));
    let other = queue.clone();
    let failed = std::thread::spawn(move || other.with(|_| panic!("a failed use")));
    assert!(failed.join().is_err());
    assert_eq!(queue.with(|_| 7), 7);
}
