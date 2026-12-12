//! The lending thread (`lent_memory.rs`): jobs run in order with the memory lent, a drain
//! returns only once every job has ended (so the memory is not touched past it), and a failed
//! job's error is answered at every drain after it while the jobs after it never run.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::{GuestAccess, RegistryError};

use super::Lender;
use crate::model::Error;

#[path = "lent_memory_staged.rs"]
mod staged;

#[path = "lent_memory_barrier.rs"]
mod barrier;

/// Memory that counts reads, and those made after it was told it is gone.
#[derive(Default)]
struct Memory {
    gone: AtomicBool,
    reads: AtomicUsize,
    late: AtomicUsize,
}

impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.gone.load(Ordering::SeqCst) {
            self.late.fetch_add(1, Ordering::SeqCst);
        }
        bytes.fill(at as u8);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

type Job = Box<dyn FnOnce(&dyn GuestAccess) -> Result<(), Error> + Send>;

/// A job that reads the byte at its place in `order` and adds it there.
fn reading(order: &Arc<Mutex<Vec<u8>>>) -> Job {
    let order = Arc::clone(order);
    Box::new(move |memory: &dyn GuestAccess| {
        std::thread::sleep(Duration::from_millis(3));
        let mut byte = [0u8];
        memory.read(u64::from(order.lock().unwrap().len() as u8), &mut byte)?;
        order.lock().unwrap().push(byte[0]);
        Ok(())
    })
}

#[test]
fn jobs_read_the_lent_memory_in_order_and_a_drain_waits_for_all_of_them() {
    let mut lender = Lender::new("test-lend").unwrap();
    let order = Arc::default();
    let memory = Memory::default();
    for _ in 0..5 {
        lender.lend(&memory, reading(&order)).unwrap();
    }
    lender.drain("a test").unwrap();
    memory.gone.store(true, Ordering::SeqCst);
    assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3, 4]);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(memory.reads.load(Ordering::SeqCst), 5);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
    // Nothing handed off since: a drain returns at once.
    lender.drain("a test").unwrap();
}

#[test]
fn a_failed_job_is_answered_at_every_drain_and_nothing_after_it_runs() {
    let mut lender = Lender::new("test-lend").unwrap();
    let order = Arc::default();
    let memory = Memory::default();
    lender.lend(&memory, reading(&order)).unwrap();
    let refused = |_: &dyn GuestAccess| Err(Error::Unsupported("a refused draw".into()));
    lender.lend(&memory, refused).unwrap();
    // Queued behind the failure, or refused at its hand-off: either way it never runs.
    let _ = lender.lend(&memory, reading(&order));
    for _ in 0..2 {
        let error = lender.drain("a test").expect_err("the refusal");
        assert!(error.to_string().contains("a refused draw"), "{error}");
    }
    assert_eq!(*order.lock().unwrap(), [0]);
    assert!(lender.lend(&memory, reading(&order)).is_err());
    assert_eq!(memory.reads.load(Ordering::SeqCst), 1);
}

#[test]
fn a_dropped_lender_has_ended_its_jobs() {
    let order = Arc::default();
    let memory = Memory::default();
    {
        let mut lender = Lender::new("test-lend").unwrap();
        for _ in 0..3 {
            lender.lend(&memory, reading(&order)).unwrap();
        }
    }
    memory.gone.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(*order.lock().unwrap(), [0, 1, 2]);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
}
