#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::Duration;

use super::super::report;
use super::*;
use crate::model::Error;
use crate::services::completion::Completion;

#[path = "in_flight_prefix.rs"]
mod prefix;

const LIMIT: Duration = Duration::from_secs(5);

struct Pending;

impl Completion for Pending {
    fn wait(&self, _: u64) -> Result<(), Error> {
        panic!("history must never wait")
    }

    fn is_done(&self, _: u64) -> bool {
        false
    }
}

// Model a fence state held until the submit thread can confirm and assign its proxy.
struct Gated {
    first: AtomicBool,
    polling: mpsc::Sender<u64>,
    assigned: Mutex<mpsc::Receiver<()>>,
    ready: bool,
}

impl Completion for Gated {
    fn wait(&self, _: u64) -> Result<(), Error> {
        panic!("history must never wait")
    }

    fn is_done(&self, serial: u64) -> bool {
        if self.first.swap(false, Ordering::SeqCst) {
            self.polling.send(serial).unwrap();
            self.assigned.lock().unwrap().recv_timeout(LIMIT).unwrap();
        }
        self.ready
    }
}

fn confirmation_during_poll(loss: bool) {
    let history = History::default();
    let (polling, entered) = mpsc::channel();
    let (assign, assigned) = mpsc::channel();
    let gated = Gated {
        first: AtomicBool::new(true),
        polling,
        assigned: Mutex::new(assigned),
        ready: false,
    };
    sent(&history, 7, &Done::new(Arc::new(gated), 41), None);
    let buffer = vk::CommandBuffer::from_raw(7);
    let available = std::thread::scope(|scope| {
        let producer = scope.spawn(|| {
            if loss {
                return Some(report::snapshot(&history));
            }
            sent(&history, 8, &Done::new(Arc::new(Pending), 42), None);
            None
        });
        assert_eq!(entered.recv_timeout(LIMIT).unwrap(), 41);
        // No scheduling guess: the poll cannot return until we release it. Rescue the
        // old implementation instead of entering its permanently blocking lock().
        let available = history.try_lock().is_ok();
        if available {
            submitted(&history, &[buffer]);
        }
        assign.send(()).unwrap();
        if let Some(text) = producer.join().unwrap() {
            assert!(text.contains("submission 1, queue unconfirmed"));
        }
        available
    });
    assert!(available, "history blocked confirmation needed by the poll");
    using(&history, |state| assert_eq!(state.sent[0].queued, Some(1)));
}

#[test]
fn pruning_allows_confirmation_while_a_proof_is_blocked() {
    confirmation_during_poll(false);
}

#[test]
fn loss_snapshot_allows_confirmation_while_a_proof_is_blocked() {
    confirmation_during_poll(true);
}

#[test]
fn a_stale_ready_poll_cannot_remove_a_reused_buffer_or_overwrite_confirmation() {
    let history = History::default();
    let (polling, entered) = mpsc::channel();
    let (assign, assigned) = mpsc::channel();
    let first = Gated {
        first: AtomicBool::new(true),
        polling,
        assigned: Mutex::new(assigned),
        ready: true,
    };
    sent(&history, 7, &Done::new(Arc::new(first), 1), None);
    let pending = Done::new(Arc::new(Pending), 2);
    std::thread::scope(|scope| {
        let sender = scope.spawn(|| sent(&history, 7, &pending, None));
        assert_eq!(entered.recv_timeout(LIMIT).unwrap(), 1);
        // The second poll of #1 returns ready before the first poll comes back.
        sent(&history, 8, &pending, None);
        let seven = vk::CommandBuffer::from_raw(7);
        let eight = vk::CommandBuffer::from_raw(8);
        submitted(&history, &[eight, seven, eight]);
        assign.send(()).unwrap();
        sender.join().unwrap();
    });
    using(&history, |state| {
        let ids = state.sent.iter().map(|s| (s.number, s.buffer, s.queued));
        assert_eq!(ids.collect::<Vec<_>>(), [(2, 7, Some(2)), (3, 8, Some(1))]);
        assert_eq!(state.queued, 2);
    });
    let text = report::snapshot(&history);
    let (_, rest) = text.split_once("submission 3, queue 1").unwrap();
    assert!(rest.contains("submission 2, queue 2"));
}

struct LastOwner {
    history: Weak<History>,
    outside: Arc<AtomicBool>,
    ready: bool,
}

impl Completion for LastOwner {
    fn wait(&self, _: u64) -> Result<(), Error> {
        panic!("history must never wait")
    }

    fn is_done(&self, _: u64) -> bool {
        self.ready
    }
}

impl Drop for LastOwner {
    fn drop(&mut self) {
        let free = self.history.upgrade().is_some_and(|h| h.try_lock().is_ok());
        self.outside.store(free, Ordering::SeqCst);
    }
}

fn disposal(ready: bool) {
    let history = Arc::new(History::default());
    let outside = Arc::new(AtomicBool::new(false));
    let owner = LastOwner {
        history: Arc::downgrade(&history),
        outside: outside.clone(),
        ready,
    };
    sent(&history, 1, &Done::new(Arc::new(owner), 1), None);
    let pending = Done::new(Arc::new(Pending), 2);
    let count = if ready { 1 } else { KEPT_SUBMISSIONS };
    for i in 0..count {
        sent(&history, i as u64 + 2, &pending, None);
    }
    let free = outside.load(Ordering::SeqCst);
    assert!(free, "last owner dropped under history");
    using(&history, |state| {
        assert_eq!(state.sent.len(), count);
        assert_eq!(state.sent[0].number, 2);
    });
}

#[test]
fn ready_proof_drops_outside_history() {
    disposal(true);
}

#[test]
fn capacity_eviction_drops_outside_history() {
    disposal(false);
}

#[test]
fn a_loss_report_owns_the_old_proof_across_pruning_and_reuse() {
    struct DuringLoss(Gated, LastOwner);

    impl Completion for DuringLoss {
        fn wait(&self, _: u64) -> Result<(), Error> {
            panic!("a report must not wait")
        }

        fn is_done(&self, serial: u64) -> bool {
            self.0.is_done(serial) && self.1.is_done(serial)
        }
    }

    let history = Arc::new(History::default());
    let outside = Arc::new(AtomicBool::new(false));
    let (polling, entered) = mpsc::channel();
    let (assign, assigned) = mpsc::channel();
    let gate = Gated {
        first: AtomicBool::new(true),
        polling,
        assigned: Mutex::new(assigned),
        ready: true,
    };
    let last = LastOwner {
        history: Arc::downgrade(&history),
        outside: outside.clone(),
        ready: true,
    };
    let owner = Arc::new(DuringLoss(gate, last));
    sent(&history, 7, &Done::new(owner, 41), None);
    std::thread::scope(|scope| {
        let loss = scope.spawn(|| report::snapshot(&history));
        assert_eq!(entered.recv_timeout(LIMIT).unwrap(), 41);
        sent(&history, 7, &Done::new(Arc::new(Pending), 42), None);
        submitted(&history, &[vk::CommandBuffer::from_raw(7)]);
        assert!(!outside.load(Ordering::SeqCst));
        assign.send(()).unwrap();
        let old = loss.join().unwrap();
        assert!(old.contains("submission 1, queue unconfirmed"));
        assert!(!old.contains("submission 2,"));
    });
    assert!(outside.load(Ordering::SeqCst));
    let live = report::snapshot(&history);
    assert!(live.contains("submission 2, queue 1"));
    assert!(!live.contains("submission 1,"));
}
