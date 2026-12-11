//! A buffer's end sends its draws and goes on (docs/waves/M7.md §28.8): an end-of-pipe write
//! whose batch isn't done is carried, lands at a later run's end once it is, or at `land`,
//! and raises its interrupt as it lands.

use crate::{Completion, Done, Draw, Error, Executor, Flush, Registers, Renderer};
use os::{GuestAccess, RegistryError};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

#[derive(Default)]
struct Memory(Mutex<Vec<(u64, u32)>>);

impl GuestAccess for Memory {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }
    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let word = u32::from_le_bytes(bytes.try_into().unwrap());
        self.0.lock().unwrap().push((at, word));
        Ok(())
    }
}

/// Batches up to `ready` are done on the device; waiting for one makes it done.
#[derive(Default)]
struct Device {
    ready: AtomicU64,
}

impl Completion for Device {
    fn wait(&self, serial: u64) -> Result<(), Error> {
        self.ready.fetch_max(serial, Ordering::SeqCst);
        Ok(())
    }
    fn is_done(&self, serial: u64) -> bool {
        serial <= self.ready.load(Ordering::SeqCst)
    }
}

/// Sends at a buffer's end; never finishes by itself.
#[derive(Default)]
struct Sending {
    device: Arc<Device>,
    sent: u64,
    finished: usize,
}

impl Renderer for Sending {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        Ok(())
    }
    fn send(&mut self, _: Flush) -> Result<Option<Done>, Error> {
        self.sent += 1;
        Ok(Some(Done::new(self.device.clone(), self.sent)))
    }
    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        self.finished += 1;
        Ok(())
    }
    fn end_buffer(&mut self) -> Result<(), Error> {
        self.send(Flush::BufferEnd).map(|_| ())
    }
}

fn eop(at: u32, value: u32) -> Vec<u32> {
    let body = [0x504, at, 1 << 29 | 2 << 24, value, 0];
    [&[0xc000_0000 | 4 << 16 | 0x47 << 8], &body[..]].concat()
}

#[test]
fn an_end_of_pipe_write_not_done_is_carried_and_lands_with_its_interrupt() {
    let memory = Memory::default();
    let mut sending = Sending::default();
    let mut executor = Executor::new().unwrap();
    executor.run(&eop(8, 11), &memory, &mut sending).unwrap();
    assert_eq!(sending.finished, 0, "the buffer's end waits for nothing");
    assert!(memory.0.lock().unwrap().is_empty(), "its batch isn't done");
    assert!(
        executor.take_events().is_empty(),
        "no interrupt before it lands"
    );
    // Done now: the next run's end lands it, before that run's own write.
    sending.device.ready.store(1, Ordering::SeqCst);
    executor.run(&eop(16, 22), &memory, &mut sending).unwrap();
    assert_eq!(*memory.0.lock().unwrap(), [(8, 11)]);
    assert_eq!(executor.take_events().len(), 1);
    // `land` waits for the rest.
    let raised = executor.land(&memory).unwrap();
    assert_eq!(*memory.0.lock().unwrap(), [(8, 11), (16, 22)]);
    assert_eq!(raised.len(), 1);
    assert!(executor.land(&memory).unwrap().is_empty());
}

/// A submission's buffers share their batches: only the last one's end sends, and a write
/// put off in an earlier one lands once its own batch is done (docs/waves/FPS-FL.md step 5).
#[test]
fn only_the_last_buffer_of_a_submission_sends_at_its_end() {
    let memory = Memory::default();
    let mut sending = Sending::default();
    let mut executor = Executor::new().unwrap();
    let none = || (0, Vec::new());
    executor
        .run_one(&[], (none(), true), &memory, &mut sending)
        .unwrap();
    assert_eq!(sending.sent, 0, "more buffers follow: nothing is sent");
    // An end-of-pipe write still sends what is before it, as its completion proof.
    executor
        .run_one(&eop(8, 11), (none(), true), &memory, &mut sending)
        .unwrap();
    assert_eq!(sending.sent, 1);
    sending.device.ready.store(1, Ordering::SeqCst);
    executor
        .run_one(&[], (none(), false), &memory, &mut sending)
        .unwrap();
    assert_eq!(
        (sending.sent, sending.finished),
        (2, 0),
        "the last one sends"
    );
    assert_eq!(*memory.0.lock().unwrap(), [(8, 11)]);
    // A buffer run by itself is the last of its submission.
    executor
        .run_pair(&[], none(), &memory, &mut sending)
        .unwrap();
    assert_eq!(sending.sent, 3);
}

/// The host's wrapper hands the buffer's end on: it is sent, not finished.
#[test]
fn the_describing_wrapper_sends_at_a_buffers_end() {
    let memory = Memory::default();
    let mut sending = Sending::default();
    let mut executor = Executor::new().unwrap();
    let mut describing = super::Describing(&mut sending);
    executor.run(&eop(8, 11), &memory, &mut describing).unwrap();
    assert_eq!((sending.finished, sending.sent), (0, 2));
}
