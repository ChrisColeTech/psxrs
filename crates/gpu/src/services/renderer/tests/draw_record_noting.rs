#![allow(clippy::expect_used)]

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

use super::Noting;

/// 64 bytes at address 0; a read past them is refused.
struct Memory(Mutex<Vec<u8>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.lock().expect("memory");
        let start = address as usize;
        let found = memory.get(start..start + bytes.len());
        let unmapped = || RegistryError::new("test", "memory", format!("{address:#x}"));
        bytes.copy_from_slice(found.ok_or_else(unmapped)?);
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.lock().expect("memory");
        memory[address as usize..][..bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
}

#[test]
fn each_read_that_succeeds_is_noted_and_gives_the_memorys_bytes() {
    let memory = Memory(Mutex::new((0..64).collect()));
    let noting = Noting::new(&memory);
    let mut four = [0; 4];
    noting.read(8, &mut four).expect("read");
    assert_eq!(four, [8, 9, 10, 11]);
    let mut two = [0; 2];
    noting.read(40, &mut two).expect("read");
    assert!(noting.read(62, &mut four).is_err(), "past the end");
    assert_eq!(noting.ranges(), vec![(8, 4), (40, 2)]);
}

#[test]
fn a_write_reaches_the_memory_and_is_not_noted() {
    let memory = Memory(Mutex::new(vec![0; 64]));
    let noting = Noting::new(&memory);
    noting.write(4, &[7, 7]).expect("write");
    assert_eq!(memory.0.lock().expect("memory")[3..7], [0, 7, 7, 0]);
    assert!(noting.ranges().is_empty());
}

#[test]
fn it_has_no_watch_and_no_sections_so_nothing_is_taken_unread() {
    let memory = Memory(Mutex::new(vec![0; 64]));
    let noting = Noting::new(&memory);
    assert!(noting.sections().is_none());
    assert!(noting.sections_for(0, 16).is_none());
    assert_eq!(noting.watch(0, 16, None), os::watch::Watched::unknown());
}
