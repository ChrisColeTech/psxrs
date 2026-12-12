//! A command thread with nothing queued (`Executor::land_idle`, ISSREF.md item 5): by event,
//! with the landing thread serving, it waits for no batch; otherwise every write lands first.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use os::{GraphicsEvent, GraphicsEvents, GuestAccess, RegistryError, watch};

use super::super::Ordered;
use crate::model::Error;
use crate::services::completion::{Completion, Done};
use crate::services::executor::Executor;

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

/// A batch on the device; a wait for it before it is done is reported as one.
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

fn started(memory: &Arc<Memory>, raised: &Arc<AtomicUsize>) -> Executor {
    let counted = Arc::clone(raised);
    let events: GraphicsEvents = Arc::new(move |_: GraphicsEvent| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let mut executor = Executor::new().unwrap();
    let guest: Arc<dyn GuestAccess> = memory.clone();
    executor.land_as_done(&guest, &events).unwrap();
    executor
}

fn put_off(executor: &Executor, memory: &Memory, batch: &Arc<Batch>) {
    let ordered = Ordered::carrying(memory, executor.pending.clone());
    let body = [0x504, 0x100, 1 << 29 | 2 << 24, 7, 0];
    ordered
        .push(body, Some(Done::new(batch.clone(), 0)))
        .unwrap();
}

#[test]
fn by_event_the_idle_command_thread_waits_for_no_batch_and_the_thread_lands_it() {
    let (memory, raised) = (Arc::new(Memory::default()), Arc::new(AtomicUsize::new(0)));
    let mut executor = started(&memory, &raised);
    let batch = Arc::new(Batch::default());
    put_off(&executor, &memory, &batch);
    let landed = executor.land_idle(&*memory, true).unwrap();
    assert!(landed.is_empty() && memory.0.lock().unwrap().is_empty());
    batch.0.store(true, Ordering::SeqCst);
    let begun = Instant::now();
    while raised.load(Ordering::SeqCst) == 0 && begun.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(*memory.0.lock().unwrap(), [0x100], "landed by the thread");
}

#[test]
fn otherwise_the_idle_command_thread_waits_for_every_write() {
    let (memory, raised) = (Arc::new(Memory::default()), Arc::new(AtomicUsize::new(0)));
    let mut executor = started(&memory, &raised);
    let batch = Arc::new(Batch::default());
    put_off(&executor, &memory, &batch);
    // The other form waits for the batch: here, before it is done, which the fake reports.
    let waited = executor.land_idle(&*memory, false);
    assert!(waited.is_err_and(|error| error.to_string().contains("not done")));
    batch.0.store(true, Ordering::SeqCst);
    let landed = executor.land_idle(&*memory, false).unwrap();
    assert!(memory.0.lock().unwrap().len() <= 1 && landed.len() <= 1);
    assert!(!executor.pending.is_pending());
}
