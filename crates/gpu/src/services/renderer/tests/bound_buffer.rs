#![allow(clippy::expect_used)]

//! A copied storage buffer through the write watch (FLWIN-DRAW D1), with no device: memory
//! whose watch keeps the contract (a look since a stamp is "unchanged" exactly when nothing
//! was written there after that stamp), and which counts its reads. A write here stands for
//! the guest's and for the device's alike: both reach the watch (FLWIN-PIC).

use std::sync::{Arc, Mutex};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::{copied, watched};
use crate::model::descriptors::BufferView;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::StreamBytes;

const AT: u64 = 0x100;
const COUNT: u32 = 64;

#[derive(Default)]
struct Guest {
    bytes: Mutex<Vec<u8>>,
    reads: Mutex<u32>,
    /// Every look and every write moves the clock; `written` is the last write's time.
    clock: Mutex<u64>,
    written: Mutex<u64>,
}

impl Guest {
    fn new() -> Self {
        let guest = Self::default();
        *guest.bytes.lock().expect("bytes") = (0..1024u32).map(|at| at as u8).collect();
        guest
    }

    fn reads(&self) -> u32 {
        *self.reads.lock().expect("reads")
    }

    /// A write of one byte, by the guest or by the device, which the watch is told of.
    fn wrote(&self, at: u64, value: u8) {
        self.bytes.lock().expect("bytes")[at as usize] = value;
        let mut clock = self.clock.lock().expect("clock");
        *clock += 1;
        *self.written.lock().expect("written") = *clock;
    }

    fn at(&self, address: u64, count: u32) -> Vec<u8> {
        let bytes = self.bytes.lock().expect("bytes");
        bytes[address as usize..(address + u64::from(count)) as usize].to_vec()
    }
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        *self.reads.lock().expect("reads") += 1;
        let memory = self.bytes.lock().expect("bytes");
        bytes.copy_from_slice(&memory[address as usize..address as usize + bytes.len()]);
        Ok(())
    }

    fn write(&self, _address: u64, _bytes: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn watch(&self, _address: u64, _length: u64, since: Option<Stamp>) -> Watched {
        let mut clock = self.clock.lock().expect("clock");
        *clock += 1;
        let written = *self.written.lock().expect("written");
        Watched {
            stamp: Some(Stamp {
                epoch: *clock,
                layout: 0,
            }),
            unchanged: since.is_some_and(|since| since.epoch >= written),
        }
    }
}

/// A V# of `count` bytes at `address`, with no stride.
fn view(address: u64, count: u32) -> BufferView {
    BufferView::from_words([address as u32, (address >> 32) as u32, count, 0])
}

fn bytes(guest: &Guest, pool: &mut Pool, address: u64, count: u32) -> StreamBytes {
    pool.draw_begins();
    copied(&view(address, count), 3, (guest, pool)).expect("the buffer's bytes")
}

#[test]
fn equal_inputs_share_the_kept_bytes_which_equal_a_fresh_read() {
    let (guest, mut pool) = (Guest::new(), Pool::default());
    let first = bytes(&guest, &mut pool, AT, COUNT);
    assert!(
        matches!(first, StreamBytes::Read(_)),
        "nothing kept yet: read"
    );
    assert_eq!(guest.reads(), 1);
    let second = bytes(&guest, &mut pool, AT, COUNT);
    let StreamBytes::Kept(kept) = &second else {
        panic!("an unchanged range is shared, not read: {second:?}");
    };
    assert_eq!(guest.reads(), 1, "no read for the reuse");
    assert_eq!(
        **kept,
        *guest.at(AT, COUNT),
        "the reuse is what a fresh read gives"
    );
    let third = bytes(&guest, &mut pool, AT, COUNT);
    let StreamBytes::Kept(again) = &third else {
        panic!("still unchanged: {third:?}");
    };
    assert!(
        Arc::ptr_eq(kept, again),
        "the same kept bytes, never a copy"
    );
}

#[test]
fn a_write_in_the_range_forces_a_read_of_the_new_bytes() {
    let (guest, mut pool) = (Guest::new(), Pool::default());
    bytes(&guest, &mut pool, AT, COUNT);
    bytes(&guest, &mut pool, AT, COUNT);
    let reads = guest.reads();
    guest.wrote(AT + 9, 0xee);
    let after = bytes(&guest, &mut pool, AT, COUNT);
    assert!(guest.reads() > reads, "a changed range is read again");
    assert_eq!(after[9], 0xee);
    assert_eq!(*after, *guest.at(AT, COUNT));
    // And the next unchanged use shares the new bytes, not the old ones.
    let next = bytes(&guest, &mut pool, AT, COUNT);
    assert!(matches!(next, StreamBytes::Kept(_)));
    assert_eq!(next[9], 0xee);
}

/// A dispatch that wrote the buffer on the device: its write reaches the watch (FLWIN-PIC's
/// `DeviceMemory`), so the draw after it reads the range again.
#[test]
fn a_device_written_range_is_read_again() {
    let (guest, mut pool) = (Guest::new(), Pool::default());
    bytes(&guest, &mut pool, AT, COUNT);
    let before = bytes(&guest, &mut pool, AT, COUNT);
    for at in 0..u64::from(COUNT) {
        guest.wrote(AT + at, 0x5a);
    }
    let after = bytes(&guest, &mut pool, AT, COUNT);
    assert_ne!(*before, *after);
    assert!(after.iter().all(|byte| *byte == 0x5a));
}

#[test]
fn another_range_is_never_given_kept_bytes() {
    let (guest, mut pool) = (Guest::new(), Pool::default());
    bytes(&guest, &mut pool, AT, COUNT);
    let longer = bytes(&guest, &mut pool, AT, COUNT + 4);
    assert!(matches!(longer, StreamBytes::Read(_)));
    assert_eq!(*longer, *guest.at(AT, COUNT + 4));
    let moved = bytes(&guest, &mut pool, AT + 4, COUNT);
    assert!(matches!(moved, StreamBytes::Read(_)));
    assert_eq!(*moved, *guest.at(AT + 4, COUNT));
}

/// A length that isn't whole dwords is padded with zeros, so it is read every time.
#[test]
fn a_ragged_length_is_read_and_padded_every_time() {
    assert!(watched(4) && watched(64));
    assert!(!watched(0) && !watched(2) && !watched(66));
    let (guest, mut pool) = (Guest::new(), Pool::default());
    for _ in 0..2 {
        let ragged = bytes(&guest, &mut pool, AT, 6);
        assert!(matches!(ragged, StreamBytes::Read(_)));
        assert_eq!(ragged.len(), 8);
        assert_eq!(ragged[..6], *guest.at(AT, 6));
        assert_eq!(ragged[6..], [0, 0]);
    }
    assert_eq!(guest.reads(), 2);
}
