//! The lending thread (`lent_memory.rs`): jobs run in order with the memory lent, a drain
//! returns only once every job has ended (so the memory is not touched past it), and a failed
//! job's error is answered at every drain after it while the jobs after it never run.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use os::{GuestAccess, RegistryError};

use super::Lender;
use crate::model::Error;

#[path = "lent_memory_staged.rs"]
mod staged;

const LIMIT: Duration = Duration::from_secs(5);
const DRAW: &str = "a refused draw";

fn refusal(error: Error, cause: &str) {
    let expected = format!("gpu bind: not supported yet: {cause}");
    assert!(
        matches!(&error, Error::Guest(text) if text == &expected),
        "{error:?}"
    );
}

// Without a gate the worker may already have published before wait_ahead.
fn handoff(result: Result<(), Error>, cause: &str, held: bool) {
    if let Err(error) = result {
        refusal(error, cause);
        assert!(!held, "refused before release");
    }
}

fn sticky(lender: &mut Lender, cause: &str) {
    for _ in 0..2 {
        refusal(lender.drain("a test").expect_err("the refusal"), cause);
    }
}

// Observe the worker record, then exercise the same below-capacity check as the
// handoff, deterministically on the error side of the enqueue / wait race.
fn published(lender: &Lender, stage: usize, cause: &'static str) -> impl FnOnce() + use<> {
    let thread = Arc::clone(&lender.threads()[stage]);
    let (send, recorded) = mpsc::channel();
    thread.on_failure(Box::new(move |error| send.send(error.clone()).unwrap()));
    move || {
        let error = recorded
            .recv_timeout(LIMIT)
            .expect("worker recorded refusal");
        refusal(error.into(), cause);
        refusal(thread.wait_ahead(super::AHEAD).unwrap_err().into(), cause);
    }
}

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

/// Use submission order, not the current log length, so a swap is observable.
fn reading(order: &Arc<Mutex<Vec<u8>>>, index: u8) -> Job {
    let order = Arc::clone(order);
    Box::new(move |memory: &dyn GuestAccess| {
        let mut byte = [0u8];
        memory.read(u64::from(index), &mut byte)?;
        order.lock().unwrap().push(byte[0]);
        Ok(())
    })
}

#[test]
fn jobs_read_the_lent_memory_in_order_and_a_drain_waits_for_all_of_them() {
    let order = Arc::default();
    let memory = Memory::default();
    let mut lender = Lender::new("test-lend").unwrap();
    for index in 0..5 {
        lender.lend(&memory, reading(&order, index)).unwrap();
    }
    lender.drain("a test").unwrap();
    memory.gone.store(true, Ordering::SeqCst);
    assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3, 4]);
    // Nothing handed off since: a drain returns at once.
    lender.drain("a test").unwrap();
    drop(lender);
    assert_eq!(memory.reads.load(Ordering::SeqCst), 5);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
}

#[test]
fn a_failed_job_is_answered_at_every_drain_and_nothing_after_it_runs() {
    for held in [false, true] {
        let order = Arc::default();
        let memory = Memory::default();
        let mut lender = Lender::new("test-lend").unwrap();
        let recorded = published(&lender, 0, DRAW);
        let (release, gate) = mpsc::channel();
        lender.lend(&memory, reading(&order, 0)).unwrap();
        let refused = move |_: &dyn GuestAccess| {
            if held {
                gate.recv_timeout(LIMIT).expect("release refusal");
            }
            Err(Error::Unsupported(DRAW.into()))
        };
        handoff(lender.lend(&memory, refused), DRAW, held);
        handoff(lender.lend(&memory, reading(&order, 1)), DRAW, held);
        if held {
            release.send(()).unwrap();
        }
        recorded();
        sticky(&mut lender, DRAW);
        memory.gone.store(true, Ordering::SeqCst);
        refusal(lender.lend(&memory, reading(&order, 2)).unwrap_err(), DRAW);
        sticky(&mut lender, DRAW);
        drop(lender);
        assert_eq!(*order.lock().unwrap(), [0]);
        assert_eq!(memory.reads.load(Ordering::SeqCst), 1);
        assert_eq!(memory.late.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn a_dropped_lender_has_ended_its_jobs() {
    let order = Arc::default();
    let memory = Memory::default();
    {
        let mut lender = Lender::new("test-lend").unwrap();
        for index in 0..3 {
            lender.lend(&memory, reading(&order, index)).unwrap();
        }
    }
    memory.gone.store(true, Ordering::SeqCst);
    assert_eq!(memory.reads.load(Ordering::SeqCst), 3);
    assert_eq!(*order.lock().unwrap(), [0, 1, 2]);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
}
