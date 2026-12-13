use super::*;
use crate::services::completion::Completion;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Probe(Mutex<Vec<String>>);
impl GuestAccess for Probe {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.0.lock().unwrap().push(format!("read {address}"));
        bytes.fill(0);
        Ok(())
    }
    fn write(&self, address: u64, _: &[u8]) -> Result<(), RegistryError> {
        self.0.lock().unwrap().push(format!("write {address}"));
        Ok(())
    }
    fn watch(&self, address: u64, _: u64, _: Option<watch::Stamp>) -> watch::Watched {
        self.0.lock().unwrap().push(format!("watch {address}"));
        watch::Watched::unknown()
    }
}
struct Fence(Arc<Probe>, bool);
impl Completion for Fence {
    fn wait(&self, serial: u64) -> Result<(), Error> {
        self.0.0.lock().unwrap().push(format!("wait {serial}"));
        if self.1 {
            Err(Error::Driver("injected wait".into()))
        } else {
            Ok(())
        }
    }
}
fn add(ordered: &Ordered<'_>, probe: &Arc<Probe>, at: u32, serial: u64, fails: bool) {
    let done = Done::new(Arc::new(Fence(probe.clone(), fails)), serial);
    ordered
        .push([0x504, at, 1 << 29, serial as u32, 0], Some(done))
        .unwrap();
}

#[test]
fn a_lander_can_win_during_the_release_wait_without_replaying_the_word() {
    struct Race(
        std::sync::Weak<Shared>,
        Arc<Probe>,
        std::sync::atomic::AtomicBool,
    );
    impl Completion for Race {
        fn wait(&self, _: u64) -> Result<(), Error> {
            if self.2.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return Ok(());
            }
            let queue = self
                .0
                .upgrade()
                .ok_or_else(|| Error::Driver("lost queue".into()))?;
            assert_eq!(
                queue.snapshot(8, 4),
                "overlap",
                "not locked across the wait"
            );
            assert_eq!(queue.land_oldest(0, &*self.1)?, Some(false));
            Ok(())
        }
    }
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    let fence = Race(Arc::downgrade(&ordered.queue), probe.clone(), false.into());
    ordered
        .push(
            [0x504, 8, 1 << 29, 42, 0],
            Some(Done::new(Arc::new(fence), 1)),
        )
        .unwrap();
    add(&ordered, &probe, 16, 2, false);
    ordered.before_release(8).unwrap();
    assert_eq!(*probe.0.lock().unwrap(), ["write 8", "wait 2", "write 16"]);
}

#[test]
fn release_drains_in_order_once_and_does_not_lose_a_lander_failure() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    add(&ordered, &probe, 8, 1, false);
    add(&ordered, &probe, 16, 2, false);
    ordered.before_release(16).unwrap();
    assert_eq!(
        *probe.0.lock().unwrap(),
        ["wait 1", "write 8", "wait 2", "write 16"]
    );
    add(&ordered, &probe, 24, 3, true);
    let (serial, _) = ordered.queue.oldest().unwrap();
    assert!(ordered.queue.land_oldest(serial, &*probe).is_err());
    let error = ordered.before_release(8).unwrap_err();
    assert!(error.to_string().contains("injected wait"));
    assert_eq!(probe.0.lock().unwrap().len(), 5, "failure was not retried");
}

#[test]
fn release_snapshot_neither_waits_for_the_queue_nor_lands_a_label() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    assert_eq!(ordered.deferred_at(4, 4), "empty");
    add(&ordered, &probe, 8, 1, false);
    assert_eq!(ordered.deferred_at(4, 4), "apart");
    assert_eq!(ordered.deferred_at(4, 8), "overlap");
    assert_eq!(ordered.deferred_at(11, 1), "overlap");
    assert_eq!(ordered.deferred_at(12, 4), "apart");
    assert_eq!(ordered.deferred_at(8, 0), "apart");
    let held = ordered.queue.entries().unwrap();
    assert_eq!(ordered.deferred_at(8, 4), "busy");
    assert_eq!(held.len(), 1);
    assert!(probe.0.lock().unwrap().is_empty());
}

#[test]
fn overlap_read_and_watch_drain_only_the_required_ordered_prefix() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    add(&ordered, &probe, 8, 1, false);
    add(&ordered, &probe, 16, 2, false);
    add(&ordered, &probe, 24, 3, false);
    ordered.read(4, &mut [0; 4]).unwrap(); // touches the edge, not the range
    ordered.read(11, &mut [0; 1]).unwrap(); // last byte must drain serial 1
    ordered.watch(19, 1, None); // last byte of serial 2
    assert_eq!(
        *probe.0.lock().unwrap(),
        [
            "read 4", "wait 1", "write 8", "read 11", "wait 2", "write 16", "watch 19"
        ]
    );
    assert_eq!(ordered.queue.entries().unwrap().len(), 1);
    ordered.settle().unwrap();
    assert!(!ordered.queue.is_pending());
}

#[test]
fn overlap_failed_wait_preserves_unpublished_suffix_and_blocks_memory_access() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    add(&ordered, &probe, 8, 1, false);
    add(&ordered, &probe, 16, 2, true);
    add(&ordered, &probe, 24, 3, false);
    assert!(ordered.read(24, &mut [0; 4]).is_err());
    assert_eq!(*probe.0.lock().unwrap(), ["wait 1", "write 8", "wait 2"]);
    assert_eq!(ordered.queue.entries().unwrap().len(), 2);
    ordered.watch(16, 4, None);
    assert_eq!(probe.0.lock().unwrap().last().unwrap(), "wait 2");
    assert!(ordered.write(24, &[1]).is_err());
    assert!(
        !probe
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|line| line == "write 24")
    );
}

#[test]
fn overlap_deferred_storage_is_bounded_even_without_draws_or_dependencies() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    for serial in 1..=words::DEFERRED_LIMIT + 1 {
        add(&ordered, &probe, 8, serial as u64, false);
        assert!(ordered.queue.entries().unwrap().len() <= words::DEFERRED_LIMIT);
    }
    assert_eq!(ordered.queue.entries().unwrap().len(), 1);
    assert_eq!(probe.0.lock().unwrap().len(), words::DEFERRED_LIMIT * 2);
    ordered.settle().unwrap();
}

/// The cap check and the push take the lock apart, so two pushers can pass the limit between
/// them; the next push still settles instead of growing the queue without end.
#[test]
fn overlap_deferred_queue_past_its_limit_still_settles() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    for serial in 1..=words::DEFERRED_LIMIT as u64 + 1 {
        let done = Done::new(Arc::new(Fence(probe.clone(), false)), serial);
        ordered.queue.entries().unwrap().push_back(Entry {
            body: [0x504, 8, 1 << 29, serial as u32, 0],
            address: 8,
            length: 4,
            done: Some(done),
            serial: 0,
            queued: false,
        });
    }
    add(&ordered, &probe, 8, 1000, false);
    let left = ordered.queue.entries().unwrap().len();
    assert_eq!(left, 1, "settled, then pushed");
    ordered.settle().unwrap();
}

/// A draw binding one buffer lands only the put-off writes that reach it, in order; every
/// other one stays queued (no wait for its batch). Unscoped sections still land them all.
#[test]
fn sections_for_a_range_lands_only_the_writes_that_reach_it() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    add(&ordered, &probe, 8, 1, false);
    add(&ordered, &probe, 64, 2, false);
    add(&ordered, &probe, 128, 3, false);
    let _ = ordered.sections_for(200, 16);
    assert!(
        probe.0.lock().unwrap().is_empty(),
        "no write reaches 200..216"
    );
    let _ = ordered.sections_for(60, 8);
    assert_eq!(
        *probe.0.lock().unwrap(),
        ["wait 1", "write 8", "wait 2", "write 64"]
    );
    assert_eq!(ordered.queue.entries().unwrap().len(), 1);
    let _ = ordered.sections();
    assert!(ordered.queue.entries().unwrap().is_empty());
}
