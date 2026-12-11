//! The host's reads and writes of guest memory wait for the device work in flight only where
//! it may write (W3): a stand-in for the wave stream counts its waits.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use os::{GuestAccess, RegistryError, watch};

use super::super::Ordered;
use crate::model::Error;
use crate::services::executor::DeviceWrites;

#[derive(Default)]
struct Memory;
impl GuestAccess for Memory {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
    fn watch(&self, _: u64, _: u64, _: Option<watch::Stamp>) -> watch::Watched {
        watch::Watched::unknown()
    }
}

/// Work in flight that may write `range`; a wait retires all of it, as the stream does.
#[derive(Default)]
struct Flight {
    range: Mutex<Option<(u64, u64)>>,
    waits: AtomicUsize,
    asked: Mutex<Vec<(u64, u64, bool)>>,
}
impl DeviceWrites for Flight {
    fn before_host(&self, address: u64, length: u64, write: bool) -> Result<(), Error> {
        self.asked.lock().unwrap().push((address, length, write));
        let mut range = self.range.lock().unwrap();
        let touched =
            range.is_some_and(|(at, bytes)| address < at + bytes && at < address + length);
        if range.is_some() && (write || touched) {
            *range = None;
            self.waits.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

fn flight(range: (u64, u64)) -> Arc<Flight> {
    let flight = Arc::new(Flight::default());
    *flight.range.lock().unwrap() = Some(range);
    flight
}

#[test]
fn a_host_read_of_what_the_device_may_write_waits_exactly_once() {
    let memory = Memory;
    let flight = flight((0x1000, 0x100));
    let ordered = Ordered::new(&memory).waiting_for(Some(flight.clone()));
    ordered.read(0x2000, &mut [0; 4]).unwrap();
    assert_eq!(
        flight.waits.load(Ordering::Relaxed),
        0,
        "a read elsewhere doesn't wait"
    );
    ordered.read(0x1080, &mut [0; 4]).unwrap();
    ordered.read(0x1080, &mut [0; 4]).unwrap();
    ordered.watch(0x1000, 0x100, None);
    assert_eq!(flight.waits.load(Ordering::Relaxed), 1);
}

#[test]
fn a_host_write_waits_for_any_work_in_flight() {
    let memory = Memory;
    let flight = flight((0x1000, 0x100));
    let ordered = Ordered::new(&memory).waiting_for(Some(flight.clone()));
    ordered.write(0x8000, &[1; 4]).unwrap();
    assert_eq!(flight.waits.load(Ordering::Relaxed), 1);
    assert_eq!(*flight.asked.lock().unwrap(), [(0x8000, 4, true)]);
}

#[test]
fn an_end_of_pipe_label_the_host_lands_waits_for_the_work_before_it() {
    let memory = Memory;
    let flight = flight((0x1000, 0x100));
    let ordered = Ordered::new(&memory).waiting_for(Some(flight.clone()));
    // A 32-bit end-of-pipe write with no batch of its own lands now, after the dispatches.
    ordered.push([0x504, 0x9000, 1 << 29, 5, 0], None).unwrap();
    assert_eq!(flight.waits.load(Ordering::Relaxed), 1);
    ordered.push([0x504, 0x9000, 1 << 29, 6, 0], None).unwrap();
    assert_eq!(
        flight.waits.load(Ordering::Relaxed),
        1,
        "nothing left in flight"
    );
}

#[test]
fn reads_by_the_device_and_a_queued_landing_ask_nothing_of_the_host_guard() {
    let memory = Memory;
    let flight = flight((0x1000, 0x100));
    let ordered = Ordered::new(&memory).waiting_for(Some(flight.clone()));
    // The device reads by address in queue order after the work: no host wait.
    let _ = ordered.sections();
    // A write the queue makes after the dispatches lands only the put-off writes before it.
    ordered.land(0x1000, 4).unwrap();
    assert!(flight.asked.lock().unwrap().is_empty());
    assert_eq!(flight.waits.load(Ordering::Relaxed), 0);
}
