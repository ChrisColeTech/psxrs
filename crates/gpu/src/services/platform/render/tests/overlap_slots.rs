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

    fn done(&self) -> bool {
        self.signal.load(Ordering::SeqCst)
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

/// Sends the active owner: a spare is made when the bound allows, the active one goes into
/// flight, the done ones are retired, and the oldest is waited for when no spare is left.
fn send(
    slots: &mut Slots<Owner>,
    active: &mut Retained<Owner>,
    retention: &Retention,
    made: &mut usize,
    fresh: impl Fn(usize) -> Owner,
) -> Arc<AtomicBool> {
    slots
        .prepare(retention, || {
            *made += 1;
            Ok(fresh(*made))
        })
        .unwrap();
    active.pending = true;
    let signal = Arc::new(AtomicBool::new(false));
    active.signal = Arc::clone(&signal);
    slots.retire(retention, Owner::done, Owner::retire).unwrap();
    slots
        .exchange(retention, |spare| std::mem::swap(&mut **active, spare))
        .unwrap();
    signal
}

#[test]
fn overlap_sending_waits_only_when_every_slot_is_in_flight() {
    let retention = Retention::default();
    let drops = Arc::new(AtomicUsize::new(0));
    let trace = Arc::new(Mutex::new(Vec::new()));
    let fresh = |id| owner(id, &drops, &trace);
    let mut active = Retained::new(fresh(0), &retention);
    let (mut slots, mut made) = (Slots::default(), 0);
    let mut signals = Vec::new();
    for _ in 0..SLOTS - 1 {
        signals.push(send(&mut slots, &mut active, &retention, &mut made, fresh));
    }
    assert_eq!(made, SLOTS - 1, "one slot is made for each batch in flight");
    assert_eq!(slots.in_flight(), SLOTS - 1);
    assert!(trace.lock().unwrap().is_empty(), "nothing was waited for");
    // A later batch done first is not retired before the oldest.
    signals[1].store(true, Ordering::SeqCst);
    slots
        .retire_done(&retention, Owner::done, Owner::retire)
        .unwrap();
    assert!(trace.lock().unwrap().is_empty());
    assert_eq!(slots.in_flight(), SLOTS - 1);
    // Every slot is in flight: the next send needs the oldest, which is done now.
    signals[0].store(true, Ordering::SeqCst);
    let mut retention_made = made;
    let last = send(
        &mut slots,
        &mut active,
        &retention,
        &mut retention_made,
        |_| panic!("a slot past the bound was made"),
    );
    assert_eq!(
        *trace.lock().unwrap(),
        [0, 1],
        "retired oldest first, done ones only"
    );
    for signal in signals.iter().skip(2).chain([&last]) {
        signal.store(true, Ordering::SeqCst);
    }
    slots.retire_all(&retention, Owner::retire).unwrap();
    assert_eq!(slots.in_flight(), 0);
    drop((slots, active));
    assert_eq!(drops.load(Ordering::SeqCst), SLOTS);
}

#[test]
fn overlap_a_retired_slot_is_reused_before_another_is_made() {
    let retention = Retention::default();
    let drops = Arc::new(AtomicUsize::new(0));
    let trace = Arc::new(Mutex::new(Vec::new()));
    let fresh = |id| owner(id, &drops, &trace);
    let mut active = Retained::new(fresh(0), &retention);
    let (mut slots, mut made) = (Slots::default(), 0);
    let first = send(&mut slots, &mut active, &retention, &mut made, fresh);
    first.store(true, Ordering::SeqCst);
    slots
        .retire(&retention, Owner::done, Owner::retire)
        .unwrap();
    assert_eq!(*trace.lock().unwrap(), [0]);
    slots
        .prepare(&retention, || panic!("a spare was left, yet one was made"))
        .unwrap();
    active.signal.store(true, Ordering::SeqCst);
    active.pending = false;
    slots.retire_all(&retention, Owner::retire).unwrap();
    drop((slots, active));
    assert_eq!(drops.load(Ordering::SeqCst), 2);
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
    assert!(slots.retire_all(&retention, Owner::retire).is_err());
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
