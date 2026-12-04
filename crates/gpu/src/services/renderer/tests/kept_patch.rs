#![allow(clippy::expect_used)]

//! Page-granular re-reads with no device: memory that says which ranges were written since a
//! stamp, and logs every read.

use std::sync::Mutex;

use os::watch::Stamp;
use os::{GuestAccess, RegistryError};

use super::{changed_bytes, patched};
use crate::services::measured::Kind;
use crate::services::renderer::pool::Pool;
use crate::services::watch_check::Watching;

const STAMP: Stamp = Stamp {
    epoch: 1,
    layout: 0,
};

struct Guest {
    bytes: Vec<u8>,
    /// What `written_since` answers.
    written: Option<Vec<(u64, u64)>>,
    reads: Mutex<Vec<(u64, usize)>>,
}

impl Guest {
    fn new(written: Option<Vec<(u64, u64)>>) -> Self {
        let bytes = (0..0x4000u32).map(|at| (at * 7) as u8).collect();
        Self {
            bytes,
            written,
            reads: Mutex::new(Vec::new()),
        }
    }

    fn reads(&self) -> Vec<(u64, usize)> {
        self.reads.lock().expect("reads").clone()
    }
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads
            .lock()
            .expect("reads")
            .push((address, bytes.len()));
        let at = address as usize;
        bytes.copy_from_slice(&self.bytes[at..at + bytes.len()]);
        Ok(())
    }

    fn write(&self, _address: u64, _bytes: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn written_since(&self, _: u64, _: u64, since: Stamp) -> Option<Vec<(u64, u64)>> {
        assert_eq!(since, STAMP);
        self.written.clone()
    }
}

/// Kept bytes of `count` at `address` that are memory's, except the given ones made stale.
fn kept_with_stale(guest: &Guest, (address, count): (u64, u64), stale: &[usize]) -> Vec<u8> {
    let mut kept = guest.bytes[address as usize..(address + count) as usize].to_vec();
    stale.iter().for_each(|&at| kept[at] ^= 0xff);
    kept
}

#[test]
fn only_the_written_ranges_are_read_and_the_result_is_a_full_read() {
    let at = (0x800, 0x3000);
    let guest = Guest::new(Some(vec![(0x1000, 0x1000), (0x3000, 0x800)]));
    // Stale bytes in the written pages only: what the title changed since the kept copy.
    let kept = kept_with_stale(&guest, at, &[0x900, 0x2900]);
    let mut pool = Pool::default();
    let patch = patched(&kept, (&guest, &mut pool), at, (STAMP, Kind::Streams))
        .expect("read")
        .expect("memory can say");
    assert_eq!(
        patch.bytes,
        guest.bytes[0x800..0x3800],
        "equal to a full read"
    );
    assert_eq!(guest.reads(), vec![(0x1000, 0x1000), (0x3000, 0x800)]);
    assert_ne!(kept, patch.bytes, "the kept copy is not changed in place");
    assert_eq!(patch.differ, vec![(0x800, 0x1000), (0x2800, 0x800)]);
    // Pages written with the same bytes: read again, and nothing differs.
    let kept = kept_with_stale(&guest, at, &[]);
    let patch = patched(&kept, (&guest, &mut pool), at, (STAMP, Kind::Streams));
    assert!(patch.expect("read").expect("can say").differ.is_empty());
}

#[test]
fn memory_that_cannot_say_or_a_kept_copy_of_another_length_reads_whole() {
    let guest = Guest::new(None);
    let mut pool = Pool::default();
    let kept = kept_with_stale(&guest, (0, 0x1000), &[]);
    let found = patched(
        &kept,
        (&guest, &mut pool),
        (0, 0x1000),
        (STAMP, Kind::Streams),
    );
    assert!(found.expect("no error").is_none());
    let guest = Guest::new(Some(vec![]));
    let found = patched(
        &kept,
        (&guest, &mut pool),
        (0, 0x2000),
        (STAMP, Kind::Streams),
    );
    assert!(found.expect("no error").is_none());
    let reading = (Kind::Streams, Watching::Streams, false);
    let bytes = changed_bytes(None, (&guest, &mut pool), (0, 0x2000), reading).expect("read");
    assert_eq!(bytes, guest.bytes[..0x2000]);
    assert_eq!(guest.reads(), vec![(0, 0x2000)], "one full read");
}

#[test]
fn checking_reads_in_full_as_well_and_uses_the_full_read() {
    let at = (0, 0x2000);
    let guest = Guest::new(Some(vec![(0, 0x1000)]));
    // A stale byte outside the written ranges: the patch would miss it, the check doesn't.
    let kept = kept_with_stale(&guest, at, &[0x1800]);
    let mut pool = Pool::default();
    let reading = (Kind::Streams, Watching::Streams, true);
    let bytes =
        changed_bytes(Some((&kept, STAMP)), (&guest, &mut pool), at, reading).expect("read");
    assert_eq!(bytes, guest.bytes[..0x2000], "checking uses the full read");
    assert_eq!(guest.reads(), vec![(0, 0x1000), (0, 0x2000)]);
}
