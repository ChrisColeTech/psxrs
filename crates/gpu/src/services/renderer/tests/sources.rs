#![allow(clippy::expect_used)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use os::{GuestAccess, RegistryError};

use super::Sources;
use crate::model::Error;

#[path = "source_scratch.rs"]
mod scratch;
#[path = "sources_watch.rs"]
mod watch;

/// Memory from 0, and how many times it was read.
struct Memory(Mutex<Vec<u8>>, AtomicUsize);

impl Memory {
    fn change(&self, address: usize) {
        self.0.lock().expect("memory")[address] ^= 1;
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.1.fetch_add(1, Ordering::Relaxed);
        let memory = self.0.lock().expect("memory");
        let start = address as usize;
        let found = memory.get(start..start + bytes.len());
        let unmapped = || RegistryError::new("test", "memory", format!("{address:#x}"));
        bytes.copy_from_slice(found.ok_or_else(unmapped)?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("making a value writes nothing")
    }
}

/// Reads a length and then that many bytes with it, as a program's loader does, and then a
/// second place.
fn load(address: u64, memory: &dyn GuestAccess) -> Result<Vec<u8>, Error> {
    let read = |address, count: usize| {
        let mut bytes = vec![0; count];
        let read = memory.read(address, &mut bytes);
        read.map(|()| bytes)
            .map_err(|e| Error::Guest(e.to_string()))
    };
    let length = read(address, 1)?[0];
    let mut bytes = read(address, length.into())?;
    bytes.extend(read(address + 0x40, 4)?);
    Ok(bytes)
}

/// A change to **any** byte that was read makes the value again, and one just past them
/// doesn't. An unchanged value costs two reads: the length is checked with its bytes.
#[test]
fn a_change_to_any_byte_read_is_noticed() {
    let memory = Memory(Mutex::new(vec![16; 0x80]), AtomicUsize::new(0));
    let mut sources = Sources::new(4);
    let mut makes = 0;
    let mut get = |memory: &Memory| {
        let value = sources.get(0, memory, |memory| {
            makes += 1;
            load(0, memory)
        });
        (value.expect("a value").to_vec(), makes)
    };
    assert_eq!(get(&memory).1, 1);
    let before = memory.1.load(Ordering::Relaxed);
    assert_eq!(get(&memory).1, 1);
    assert_eq!(memory.1.load(Ordering::Relaxed) - before, 2);
    for (count, address) in (2..).zip((1..16).chain(0x40..0x44).chain([0])) {
        memory.change(address);
        let (value, makes) = get(&memory);
        assert_eq!(makes, count, "the byte at {address:#x}");
        assert_eq!(value, load(0, &memory).expect("loaded"));
        assert_eq!(get(&memory).1, count, "kept again");
    }
    let kept = get(&memory).1;
    for address in [0x3f, 0x44] {
        memory.change(address);
        assert_eq!(get(&memory).1, kept, "{address:#x} was not read");
    }
}

/// A value that can't be read again is made again, and then fails as it would have.
#[test]
fn unmapped_memory_is_not_answered_from_what_was_kept() {
    let memory = Memory(Mutex::new(vec![16; 0x80]), AtomicUsize::new(0));
    let mut sources = Sources::new(4);
    let mut get = |memory: &Memory| sources.get(0, memory, |memory| load(0, memory));
    assert!(get(&memory).is_ok());
    memory.0.lock().expect("memory").truncate(0x42);
    assert!(matches!(get(&memory), Err(Error::Guest(_))));
}
