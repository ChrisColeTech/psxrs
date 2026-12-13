use super::*;
use std::sync::atomic::AtomicUsize;

struct Switch {
    ready: AtomicBool,
    polls: AtomicUsize,
}

impl Completion for Switch {
    fn wait(&self, _: u64) -> Result<(), Error> {
        panic!("a history poll cannot retire work")
    }

    fn is_done(&self, _: u64) -> bool {
        self.polls.fetch_add(1, Ordering::SeqCst);
        self.ready.load(Ordering::SeqCst)
    }
}

#[test]
fn a_full_ring_prunes_only_the_old_ready_prefix() {
    let history = History::default();
    let owner = Arc::new(Switch {
        ready: AtomicBool::new(false),
        polls: AtomicUsize::new(0),
    });
    for n in 1..=KEPT_SUBMISSIONS as u64 {
        sent(&history, n, &Done::new(owner.clone(), n), None);
    }
    assert_eq!(owner.polls.swap(0, Ordering::SeqCst), KEPT_SUBMISSIONS - 1);
    owner.ready.store(true, Ordering::SeqCst);
    sent(&history, 1, &Done::new(owner.clone(), 99), None);
    // Even though the new ticket is ready too, its own handoff must not poll it.
    assert_eq!(owner.polls.load(Ordering::SeqCst), KEPT_SUBMISSIONS);
    using(&history, |state| {
        assert_eq!(state.sent.len(), 1);
        assert_eq!(state.sent[0].number, KEPT_SUBMISSIONS as u64 + 1);
    });
}

struct Failed;

impl Completion for Failed {
    fn wait(&self, _: u64) -> Result<(), Error> {
        Err(Error::Driver("rejected".into()))
    }
}

#[test]
fn eviction_of_a_pending_head_does_not_prune_a_later_failed_ticket() {
    let history = History::default();
    let pending = Done::new(Arc::new(Pending), 1);
    let failed = Done::new(Arc::new(Failed), 2);
    sent(&history, 1, &pending, None);
    sent(&history, 2, &failed, None);
    for i in 3..=KEPT_SUBMISSIONS as u64 + 1 {
        sent(&history, i, &pending, None);
    }
    let text = report::snapshot(&history);
    assert!(text.contains("submission 2, queue unconfirmed (command buffer 0x2): ready or failed"));
    assert!(!text.contains(": finished,"));
    sent(&history, 100, &pending, None);
    using(&history, |state| {
        assert_eq!(state.sent[0].number, 3);
        assert_eq!(state.sent.len(), KEPT_SUBMISSIONS);
    });
    assert!(failed.wait().is_err());
}

#[test]
fn probe_keeps_bounded_generations_without_polling_or_retaining_a_fence() {
    let history = History::default();
    let owner = Arc::new(Switch {
        ready: AtomicBool::new(true),
        polls: AtomicUsize::new(0),
    });
    let buffer = vk::CommandBuffer::from_raw(7);
    for serial in 1..=KEPT_SUBMISSIONS as u64 + 1 {
        let proof = probe::Generation::new(11, serial);
        proof.note(serial - 1, "stale result");
        let done = Done::new(owner.clone(), serial);
        sent(&history, 7, &done, Some(proof));
        if serial == 1 {
            submitted(&history, &[buffer]);
        }
    }
    submitted(&history, &[buffer]);
    let text = report::snapshot(&history);
    assert_eq!(text.matches("snapshot only").count(), KEPT_SUBMISSIONS);
    assert_eq!(
        text.matches("queue unconfirmed").count(),
        KEPT_SUBMISSIONS - 1
    );
    assert!(!text.contains("stale result") && !text.contains("fence 0xb/1:"));
    assert!(text.contains("fence 0xb/2: unobserved"));
    using(&history, |state| {
        assert_eq!(state.sent.back().unwrap().queued, Some(2));
        assert!(state.sent.iter().all(|s| s.done.is_none()));
    });
    assert_eq!(owner.polls.load(Ordering::SeqCst), 0);
    assert_eq!(Arc::strong_count(&owner), 1);
}
