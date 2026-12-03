use super::*;
use crate::services::completion::Completion;
use std::sync::Arc;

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
    assert_eq!(ordered.queue.lock().unwrap().len(), 1);
    ordered.settle().unwrap();
    assert!(!ordered.pending.load(Ordering::Acquire));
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
    assert_eq!(ordered.queue.lock().unwrap().len(), 2);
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
        assert!(ordered.queue.lock().unwrap().len() <= words::DEFERRED_LIMIT);
    }
    assert_eq!(ordered.queue.lock().unwrap().len(), 1);
    assert_eq!(probe.0.lock().unwrap().len(), words::DEFERRED_LIMIT * 2);
    ordered.settle().unwrap();
}
