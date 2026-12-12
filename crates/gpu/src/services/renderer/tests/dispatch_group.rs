//! A dispatch group (`dispatch_group.rs`, WAIT-FL step 1): a dispatch leaves the draws handed
//! off before it reading; its settle waits for them before anything is applied, a settle with
//! no dispatch waits for nothing, and the live reads are asked once with every dispatch's
//! stores (any memory once one may store anywhere).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::{GuestAccess, RegistryError};

use super::{Group, Noted};
use crate::model::Error;
use crate::services::platform::Lender;

struct Memory;

impl GuestAccess for Memory {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

/// What each apply saw: the draws still reading, the stores asked about, and the write.
type Seen = Arc<Mutex<Vec<(usize, Option<Option<Vec<(u64, u64)>>>, bool)>>>;

/// A group over one slow lending thread; `reading` counts the draws not yet read.
fn group(lender: &Lender, reading: &Arc<AtomicUsize>, seen: &Seen) -> Group {
    let (reading, seen) = (Arc::clone(reading), Arc::clone(seen));
    let apply = move |noted: &Noted| {
        let asked = noted.asked().map(|stored| stored.map(<[_]>::to_vec));
        let row = (reading.load(Ordering::SeqCst), asked, noted.wrote);
        seen.lock().unwrap().push(row);
        Ok::<(), Error>(())
    };
    Group::applying(lender.drainer(), Box::new(apply))
}

fn hand_off(lender: &mut Lender, reading: &Arc<AtomicUsize>) {
    let reading = Arc::clone(reading);
    reading.fetch_add(1, Ordering::SeqCst);
    let job = move |_: &dyn GuestAccess| {
        std::thread::sleep(Duration::from_millis(20));
        reading.fetch_sub(1, Ordering::SeqCst);
        Ok(())
    };
    lender.lend(&Memory, job).unwrap();
}

#[test]
fn a_dispatch_leaves_the_draws_reading_and_its_settle_waits_for_them_first() {
    let mut lender = Lender::new("test-group").unwrap();
    let (reading, seen) = (Arc::new(AtomicUsize::new(0)), Seen::default());
    let group = group(&lender, &reading, &seen);
    hand_off(&mut lender, &reading);
    hand_off(&mut lender, &reading);
    group.dispatching();
    group.stores(Some(&[(0x1000, 0x40)]));
    group.stores(Some(&[(0x8000, 4)]));
    group.wrote();
    // Recorded with the draws still read: nothing waited for them.
    assert_eq!(reading.load(Ordering::SeqCst), 2);
    group.settle("a run's send").unwrap();
    let stores = vec![(0x1000, 0x40), (0x8000, 4)];
    assert_eq!(*seen.lock().unwrap(), [(0, Some(Some(stores)), true)]);
    // Settled once: the next settle has nothing to do.
    group.settle("a run's send").unwrap();
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn a_settle_with_no_dispatch_waits_for_nothing_and_the_recorders_waits_for_every_draw() {
    let mut lender = Lender::new("test-group").unwrap();
    let (reading, seen) = (Arc::new(AtomicUsize::new(0)), Seen::default());
    let group = group(&lender, &reading, &seen);
    hand_off(&mut lender, &reading);
    group.settle("a run's send").unwrap();
    assert_eq!(reading.load(Ordering::SeqCst), 1, "no dispatch: no wait");
    group.settled("the recorder").unwrap();
    assert_eq!(reading.load(Ordering::SeqCst), 0);
    assert!(
        seen.lock().unwrap().is_empty(),
        "nothing noted, nothing applied"
    );
}

#[test]
fn one_dispatch_that_may_store_anywhere_asks_the_live_reads_about_any_memory() {
    let lender = Lender::new("test-group").unwrap();
    let (reading, seen) = (Arc::new(AtomicUsize::new(0)), Seen::default());
    let group = group(&lender, &reading, &seen);
    group.dispatching();
    group.stores(Some(&[(0x1000, 0x40)]));
    group.stores(None);
    group.stores(Some(&[(0x2000, 4)]));
    group.settle("a run's send").unwrap();
    assert_eq!(*seen.lock().unwrap(), [(0, Some(None), false)]);
}
