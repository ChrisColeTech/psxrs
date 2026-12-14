//! The landing thread (`lander.rs`): a put-off write lands, and raises its interrupt, when its
//! batch is done on the device, with no run asking; in the packets' order; once.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use os::{GraphicsEvent, GraphicsEvents, GuestAccess, RegistryError, watch};

use super::super::deferred::Ordered;
use super::super::{DeviceWrites, Executor};
use crate::model::Error;
use crate::services::completion::{Completion, Done};

#[path = "dispatch_cost_labels.rs"]
mod dispatch_cost;

/// Guest memory that lists the addresses written.
#[derive(Default)]
struct Memory(Mutex<Vec<u64>>);
impl GuestAccess for Memory {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }
    fn write(&self, address: u64, _: &[u8]) -> Result<(), RegistryError> {
        self.0.lock().unwrap().push(address);
        Ok(())
    }
    fn watch(&self, _: u64, _: u64, _: Option<watch::Stamp>) -> watch::Watched {
        watch::Watched::unknown()
    }
}

/// A batch on the device: done when the test says so. A wait before then is the test's fault.
#[derive(Default)]
struct Batch(AtomicBool);
impl Completion for Batch {
    fn wait(&self, _: u64) -> Result<(), Error> {
        match self.0.load(Ordering::SeqCst) {
            true => Ok(()),
            false => Err(Error::Driver("waited for a batch not done".into())),
        }
    }
    fn is_done(&self, _: u64) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Device work in flight whose last run sent is `runs`; it lists what the host asks of it.
struct Flight(Arc<Batch>, Mutex<Vec<(u64, u64)>>);
impl DeviceWrites for Flight {
    fn before_host(&self, address: u64, length: u64, _: bool) -> Result<(), Error> {
        self.1.lock().unwrap().push((address, length));
        Ok(())
    }
    fn sent(&self) -> Option<Done> {
        Some(Done::new(self.0.clone(), 0))
    }
}

struct Run {
    executor: Executor,
    memory: Arc<Memory>,
    raised: Arc<AtomicUsize>,
}

fn run() -> Run {
    let (memory, raised) = (Arc::new(Memory::default()), Arc::new(AtomicUsize::new(0)));
    let counted = Arc::clone(&raised);
    let events: GraphicsEvents = Arc::new(move |_: GraphicsEvent| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let mut executor = Executor::new().unwrap();
    let guest: Arc<dyn GuestAccess> = memory.clone();
    executor.land_as_done(&guest, &events).unwrap();
    executor.land_as_done(&guest, &events).unwrap();
    Run {
        executor,
        memory,
        raised,
    }
}

/// A 32-bit end-of-pipe write at `at` that raises an interrupt, put off behind `batch`.
fn put_off(ordered: &Ordered<'_>, at: u32, batch: &Arc<Batch>) {
    let done = Done::new(batch.clone(), 0);
    let body = [0x504, at, 1 << 29 | 2 << 24, 7, 0];
    ordered.push(body, Some(done)).unwrap();
}

fn within(what: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while !what() && started.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(1));
    }
    what()
}

/// Before the thread a write landed only when a run asked, and its interrupt was raised at
/// that run's end: here no run asks.
#[test]
fn a_put_off_write_lands_and_raises_when_its_batch_is_done_with_no_run_asking() {
    let run = run();
    let (first, second) = (Arc::new(Batch::default()), Arc::new(Batch::default()));
    let ordered = Ordered::carrying(&*run.memory, run.executor.pending.clone());
    put_off(&ordered, 0x100, &first);
    put_off(&ordered, 0x200, &second);
    second.0.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(20));
    assert!(
        run.memory.0.lock().unwrap().is_empty() && run.raised.load(Ordering::SeqCst) == 0,
        "the later one is done, the earlier is not: neither lands"
    );
    first.0.store(true, Ordering::SeqCst);
    assert!(within(|| run.raised.load(Ordering::SeqCst) == 2));
    assert_eq!(*run.memory.0.lock().unwrap(), [0x100, 0x200], "in order");
    assert!(!run.executor.pending.is_pending());
    assert_eq!(
        ordered.take_raised(),
        0,
        "raised by the thread, not the run"
    );
}

#[test]
fn a_write_a_run_lands_first_is_not_landed_again() {
    let run = run();
    let batch = Arc::new(Batch::default());
    let ordered = Ordered::carrying(&*run.memory, run.executor.pending.clone());
    put_off(&ordered, 0x100, &batch);
    std::thread::sleep(Duration::from_millis(5));
    batch.0.store(true, Ordering::SeqCst);
    ordered.settle().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    let landed = ordered.take_raised() + run.raised.load(Ordering::SeqCst);
    assert_eq!(landed, 1, "one interrupt, whichever landed it");
    assert_eq!(*run.memory.0.lock().unwrap(), [0x100]);
}

/// The proof is the batch's and that of the dispatches sent before the packet: with both
/// done the write waits only for the work that uses its own bytes, not for all in flight.
#[test]
fn a_write_waits_for_the_dispatches_sent_before_it_and_then_only_for_its_own_bytes() {
    let run = run();
    let (batch, runs) = (Arc::new(Batch::default()), Arc::new(Batch::default()));
    let flight = Arc::new(Flight(runs.clone(), Mutex::default()));
    let device: Arc<dyn DeviceWrites> = flight.clone();
    let ordered =
        Ordered::carrying(&*run.memory, run.executor.pending.clone()).waiting_for(Some(device));
    put_off(&ordered, 0x100, &batch);
    batch.0.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        run.raised.load(Ordering::SeqCst),
        0,
        "its batch is done, the dispatches before it are not"
    );
    runs.0.store(true, Ordering::SeqCst);
    assert!(within(|| run.raised.load(Ordering::SeqCst) == 1));
    assert_eq!(*flight.1.lock().unwrap(), [(0x100, 4)]);
}

/// Step 3: device work that only reads a put-off label's bytes has the queue write the word
/// ahead of it, with no wait for the label's batch (a wait here fails: it is not done).
#[test]
fn a_reader_has_a_put_off_word_queued_once_and_the_write_stays_put_off() {
    let memory = Memory::default();
    let ordered = Ordered::new(&memory);
    let batch = Arc::new(Batch::default());
    put_off(&ordered, 0x100, &batch);
    let queued = std::cell::RefCell::new(Vec::new());
    let mut queue = |at, word| {
        queued.borrow_mut().push((at, word));
        true
    };
    assert!(
        ordered.queue_pending(0x200, 0x100, &mut queue),
        "none there"
    );
    assert!(ordered.queue_pending(0x80, 0x100, &mut queue));
    assert!(
        ordered.queue_pending(0x80, 0x100, &mut queue),
        "queued once"
    );
    assert_eq!(*queued.borrow(), [(0x100, 7)]);
    assert!(memory.0.lock().unwrap().is_empty(), "still put off");
    put_off(&ordered, 0x300, &batch);
    assert!(
        !ordered.queue_pending(0x300, 4, &mut |_, _| false),
        "refused"
    );
    ordered
        .push(
            [0x504, 0x400, 3 << 29, 0, 0],
            Some(Done::new(batch.clone(), 0)),
        )
        .unwrap();
    assert!(!ordered.queue_pending(0x400, 8, &mut queue), "a clock");
    assert!(
        ordered.read(0x100, &mut [0; 4]).is_err(),
        "a host read waits"
    );
    batch.0.store(true, Ordering::SeqCst);
    ordered.settle().unwrap();
    assert_eq!(*memory.0.lock().unwrap(), [0x100, 0x300, 0x400]);
}

#[test]
fn the_thread_ends_with_its_executor_and_leaves_the_writes_put_off() {
    let run = run();
    let batch = Arc::new(Batch::default());
    let pending = run.executor.pending.clone();
    let ordered = Ordered::carrying(&*run.memory, pending.clone());
    put_off(&ordered, 0x100, &batch);
    drop(run.executor);
    batch.0.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(20));
    assert!(pending.is_pending(), "no thread lands it now");
    ordered.settle().unwrap();
    assert_eq!(ordered.take_raised(), 1, "the run does");
}
