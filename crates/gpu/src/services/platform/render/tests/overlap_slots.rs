use super::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

struct Owner {
    id: usize,
    pending: bool,
    signal: Arc<AtomicBool>,
    drops: Arc<AtomicUsize>,
    trace: Arc<Mutex<Vec<usize>>>,
}
impl Owner {
    fn retire(&mut self) -> Result<(), Error> {
        if !self.signal.load(Ordering::SeqCst) {
            return Err(Error::Driver("injected failed wait".into()));
        }
        self.pending = false;
        self.trace.lock().unwrap().push(self.id);
        Ok(())
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        assert!(
            !self.pending,
            "freed an in-flight command/arena/query/resource lease"
        );
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}
fn owner(id: usize, drops: &Arc<AtomicUsize>, trace: &Arc<Mutex<Vec<usize>>>) -> Owner {
    Owner {
        id,
        pending: false,
        signal: Arc::new(AtomicBool::new(false)),
        drops: Arc::clone(drops),
        trace: Arc::clone(trace),
    }
}

#[test]
fn overlap_two_submissions_reuse_only_completed_oldest_slot() {
    let retention = Retention::default();
    let drops = Arc::new(AtomicUsize::new(0));
    let trace = Arc::new(Mutex::new(Vec::new()));
    let mut active = Retained::new(owner(0, &drops, &trace), &retention);
    let mut slots = Slots::default();
    slots
        .prepare(&retention, || Ok(owner(1, &drops, &trace)))
        .unwrap();
    active.pending = true;
    let first = Arc::clone(&active.signal);
    slots
        .exchange(&retention, |spare| std::mem::swap(&mut *active, spare))
        .unwrap();
    assert_eq!(active.id, 1);
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    // Record and submit the second batch while the first fence is still unsignalled.
    active.pending = true;
    let second = Arc::clone(&active.signal);
    assert!(!first.load(Ordering::SeqCst));
    second.store(true, Ordering::SeqCst);
    assert!(
        trace.lock().unwrap().is_empty(),
        "a later fence cannot recycle earlier storage"
    );
    first.store(true, Ordering::SeqCst);
    slots.retire(&retention, Owner::retire).unwrap();
    slots
        .exchange(&retention, |spare| std::mem::swap(&mut *active, spare))
        .unwrap();
    assert_eq!(active.id, 0);
    assert!(!active.pending);
    slots
        .prepare(&retention, || panic!("a third slot was allocated"))
        .unwrap();
    slots.retire(&retention, Owner::retire).unwrap();
    assert_eq!(*trace.lock().unwrap(), [0, 1]);
    drop((slots, active));
    assert_eq!(drops.load(Ordering::SeqCst), words::SLOTS);
}

#[test]
fn overlap_failed_oldest_wait_retains_both_submitted_owners_and_refuses_reuse() {
    let retention = Retention::default();
    let drops = Arc::new(AtomicUsize::new(0));
    let trace = Arc::new(Mutex::new(Vec::new()));
    let mut active = Retained::new(owner(0, &drops, &trace), &retention);
    let mut slots = Slots::default();
    slots
        .prepare(&retention, || Ok(owner(1, &drops, &trace)))
        .unwrap();
    active.pending = true;
    slots
        .exchange(&retention, |spare| std::mem::swap(&mut *active, spare))
        .unwrap();
    active.pending = true;
    assert!(slots.retire(&retention, Owner::retire).is_err());
    assert!(slots.exchange(&retention, |_| panic!("reused")).is_err());
    assert!(slots.prepare(&retention, || panic!("allocated")).is_err());
    drop((slots, active));
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    assert!(trace.lock().unwrap().is_empty());
}

#[test]
fn overlap_spare_allocation_refusal_keeps_active_recording_owned() {
    let retention = Retention::default();
    let drops = Arc::new(AtomicUsize::new(0));
    let trace = Arc::new(Mutex::new(Vec::new()));
    let active = Retained::new(owner(0, &drops, &trace), &retention);
    let mut slots = Slots::<Owner>::default();
    assert!(
        slots
            .prepare(&retention, || Err(Error::Driver("allocation".into())))
            .is_err()
    );
    assert!(retention.check().is_ok());
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    drop((slots, active));
    assert_eq!(drops.load(Ordering::SeqCst), 1);
}
