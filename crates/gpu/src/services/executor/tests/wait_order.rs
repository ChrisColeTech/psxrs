//! A memory wait met in queue order: by a label the packets before it put off (no wait for its
//! draws, nothing landed), by a label the device makes after the dispatches, by memory itself,
//! and not by a clock, a part of a write, or a word both kinds write.

use std::sync::{Arc, Mutex};

use os::{GuestAccess, RegistryError, watch};

use super::super::Ordered;
use super::met_in_order;
use crate::model::Error;
use crate::services::completion::{Completion, Done};

/// Memory holding 7 at every word, which logs what is done to it.
#[derive(Default)]
struct Probe(Mutex<Vec<String>>);

impl GuestAccess for Probe {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.0.lock().unwrap().push(format!("read {address}"));
        bytes.copy_from_slice(&7u32.to_le_bytes()[..bytes.len()]);
        Ok(())
    }
    fn write(&self, address: u64, _: &[u8]) -> Result<(), RegistryError> {
        self.0.lock().unwrap().push(format!("write {address}"));
        Ok(())
    }
    fn watch(&self, _: u64, _: u64, _: Option<watch::Stamp>) -> watch::Watched {
        watch::Watched::unknown()
    }
}

struct Fence(Arc<Probe>);

impl Completion for Fence {
    fn wait(&self, serial: u64) -> Result<(), Error> {
        self.0.0.lock().unwrap().push(format!("wait {serial}"));
        Ok(())
    }
}

/// An end-of-pipe write of `select` (1: a word, 2: two, 3: a clock) at `address`, put off.
fn label(ordered: &Ordered<'_>, probe: &Arc<Probe>, (address, select): (u32, u32), data: u32) {
    let done = Done::new(Arc::new(Fence(Arc::clone(probe))), 1);
    let body = [0x504, address, select << 29, data, data + 1];
    ordered.push(body, Some(done)).unwrap();
}

/// Whether a wait on memory at `address` for a word equal (function 3) to `reference` is met,
/// with the device's queued word `queued` at `0x400`.
fn met(ordered: &Ordered<'_>, (address, reference): (u32, u32), queued: Queued) -> bool {
    let body = [3 | 1 << 4, address, 0, reference, u32::MAX];
    let device = |at: u64| if at == 0x400 { queued } else { None };
    met_in_order(&body, ordered, device).unwrap()
}

type Queued = Option<Option<u32>>;

#[test]
fn a_label_put_off_before_the_wait_meets_it_with_nothing_waited_for() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    label(&ordered, &probe, (0x100, 1), 41);
    label(&ordered, &probe, (0x100, 1), 42);
    assert!(met(&ordered, (0x100, 42), None), "the last one counts");
    assert!(!met(&ordered, (0x100, 41), None));
    let log = probe.0.lock().unwrap().clone();
    assert!(
        log.is_empty(),
        "no draws waited for, nothing landed: {log:?}"
    );
    // A 64-bit label's high word, and memory where nothing is put off.
    label(&ordered, &probe, (0x200, 2), 50);
    assert!(met(&ordered, (0x204, 51), None));
    assert!(met(&ordered, (0x300, 7), None));
    assert_eq!(*probe.0.lock().unwrap(), ["read 768"]);
}

#[test]
fn a_label_the_device_makes_after_the_dispatches_meets_it() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    assert!(met(&ordered, (0x400, 3), Some(Some(3))));
    assert!(!met(&ordered, (0x400, 7), Some(Some(3))), "not memory's 7");
    assert!(
        !met(&ordered, (0x400, 7), Some(None)),
        "a copy there: can't say"
    );
    label(&ordered, &probe, (0x400, 1), 3);
    assert!(!met(&ordered, (0x400, 3), Some(Some(3))), "both write it");
}

#[test]
fn a_clock_a_part_of_a_write_or_a_register_wait_is_not_met_here() {
    let probe = Arc::new(Probe::default());
    let ordered = Ordered::new(&*probe);
    label(&ordered, &probe, (0x100, 3), 0);
    label(&ordered, &probe, (0x200, 1), 9);
    assert!(!met(&ordered, (0x100, 0), None), "a clock");
    assert!(!met(&ordered, (0x1fe, 9), None), "part of a word");
    let register = [3, 0x100, 0, 7, u32::MAX];
    assert!(
        !met_in_order(&register, &ordered, |_| None).unwrap(),
        "a register wait"
    );
}
