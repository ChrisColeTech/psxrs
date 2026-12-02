#![allow(clippy::expect_used)]

//! The checked memory and the write watch (READS.md (g)): a range it refuses can never be
//! unchanged, so a PS5 texture over a render target is read, and refused, as before.

use std::sync::Mutex;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::Checked;

/// Memory whose watch always says unchanged, and notes each look.
#[derive(Default)]
struct Unchanged {
    looks: Mutex<Vec<(u64, u64)>>,
}

impl GuestAccess for Unchanged {
    fn read(&self, _address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }

    fn write(&self, _address: u64, _bytes: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn watch(&self, address: u64, length: u64, _since: Option<Stamp>) -> Watched {
        self.looks.lock().expect("looks").push((address, length));
        Watched {
            stamp: Some(Stamp::default()),
            unchanged: true,
        }
    }
}

/// Refuses anything that touches 0x2000 to 0x3000, as a target there would.
fn target(address: u64, bytes: u64) -> Result<(), String> {
    if address < 0x3000 && address + bytes > 0x2000 {
        return Err(format!("{address:#x}+{bytes:#x} is a target's"));
    }
    Ok(())
}

#[test]
fn a_refused_range_is_unknown_and_memory_is_not_asked() {
    let memory = Unchanged::default();
    let checked = Checked::new(&memory, &target);
    assert_eq!(checked.watch(0x1800, 0x1000, None), Watched::unknown());
    assert_eq!(checked.watch(0x2fff, 1, None), Watched::unknown());
    assert!(memory.looks.lock().expect("looks").is_empty());
    let mut bytes = [0u8; 4];
    assert!(
        checked.read(0x2000, &mut bytes).is_err(),
        "and the read is refused"
    );
}

#[test]
fn an_allowed_range_is_asked_of_memory() {
    let memory = Unchanged::default();
    let checked = Checked::new(&memory, &target);
    let watched = checked.watch(0x3000, 0x1000, Some(Stamp::default()));
    assert!(watched.unchanged);
    assert_eq!(*memory.looks.lock().expect("looks"), vec![(0x3000, 0x1000)]);
}
