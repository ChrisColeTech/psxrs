//! S7d-2: kept values of at least `PROGRAM_WATCH_BYTES` ask the write watch first. Memory here
//! keeps a look counter and the look after which it was last written, as the runner's tracker
//! answers (`lift_protocol/write_watch.rs`).

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::super::Sources;
use crate::constants::PROGRAM_WATCH_BYTES;
use crate::model::Error;

const BIG: usize = PROGRAM_WATCH_BYTES as usize + 88;

#[derive(Default)]
struct Watching {
    bytes: Mutex<Vec<u8>>,
    reads: AtomicU64,
    looks: AtomicU64,
    /// The first look that comes after the last write.
    written: AtomicU64,
}

impl Watching {
    fn new() -> Self {
        let watching = Self::default();
        *watching.bytes.lock().expect("bytes") = (0..0x1000).map(|at| at as u8).collect();
        watching
    }

    /// A CPU write of `byte` at `address`, after every look so far.
    fn write_byte(&self, address: usize, byte: u8) {
        self.bytes.lock().expect("bytes")[address] = byte;
        let next = self.looks.load(Ordering::Relaxed) + 1;
        self.written.store(next, Ordering::Relaxed);
    }

    fn counts(&self) -> (u64, u64) {
        let reads = self.reads.load(Ordering::Relaxed);
        (reads, self.looks.load(Ordering::Relaxed))
    }
}

impl GuestAccess for Watching {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        let held = self.bytes.lock().expect("bytes");
        let at = address as usize;
        bytes.copy_from_slice(&held[at..at + bytes.len()]);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("making a value writes nothing")
    }

    fn watch(&self, _: u64, _: u64, since: Option<Stamp>) -> Watched {
        let epoch = self.looks.fetch_add(1, Ordering::Relaxed) + 1;
        let written = self.written.load(Ordering::Relaxed);
        Watched {
            stamp: Some(Stamp { epoch, layout: 0 }),
            unchanged: since.is_some_and(|since| since.epoch >= written),
        }
    }
}

fn make(size: usize) -> impl Fn(&dyn GuestAccess) -> Result<Vec<u8>, Error> {
    move |memory| {
        let mut bytes = vec![0; size];
        let read = memory.read(0x100, &mut bytes);
        read.map(|()| bytes)
            .map_err(|e| Error::Guest(e.to_string()))
    }
}

/// Made: one read. First use: a look with no stamp, so a full compare that gives it one.
/// After that, "unchanged" uses it with a look and no read.
#[test]
fn an_unchanged_watched_value_is_used_without_reading() {
    let (memory, mut sources) = (Watching::new(), Sources::new(8));
    let first = sources.get(0x100, &memory, make(BIG)).expect("made");
    assert_eq!(memory.counts(), (1, 0));
    let again = sources.get(0x100, &memory, make(BIG)).expect("kept");
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(memory.counts(), (2, 1), "compared under its first look");
    for _ in 0..10 {
        let kept = sources.get(0x100, &memory, make(BIG)).expect("kept");
        assert!(Arc::ptr_eq(&first, &kept));
    }
    assert_eq!(memory.counts(), (2, 11), "looks only");
}

/// A write of the same byte: the watch says changed, the compare finds every byte equal, so
/// the value stays and takes the new look's stamp. A different byte makes it again.
#[test]
fn a_write_is_compared_in_full_and_a_change_makes_the_value_again() {
    let (memory, mut sources) = (Watching::new(), Sources::new(8));
    let first = sources.get(0x100, &memory, make(BIG)).expect("made");
    sources.get(0x100, &memory, make(BIG)).expect("stamped");
    let same = memory.bytes.lock().expect("bytes")[0x180];
    memory.write_byte(0x180, same);
    let kept = sources.get(0x100, &memory, make(BIG)).expect("same bytes");
    assert!(Arc::ptr_eq(&first, &kept));
    assert_eq!(memory.counts(), (3, 2), "read and compared");
    sources
        .get(0x100, &memory, make(BIG))
        .expect("unchanged again");
    assert_eq!(memory.counts(), (3, 3), "the new stamp holds");
    memory.write_byte(0x180, same ^ 0xff);
    let made = sources.get(0x100, &memory, make(BIG)).expect("made again");
    assert!(!Arc::ptr_eq(&first, &made));
    assert_eq!(made[0x80], same ^ 0xff, "the new byte");
}

/// Below the threshold, no look: every use reads and compares, as before S7d-2.
#[test]
fn a_small_value_is_never_watched() {
    let (memory, mut sources) = (Watching::new(), Sources::new(8));
    let small = PROGRAM_WATCH_BYTES as usize - 1;
    for _ in 0..4 {
        sources.get(0x100, &memory, make(small)).expect("value");
    }
    assert_eq!(memory.counts(), (4, 0));
}
