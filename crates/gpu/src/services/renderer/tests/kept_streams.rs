#![allow(clippy::expect_used)]

//! Kept streams and the write watch (READS.md (g)), with no device: memory whose watch says
//! what each test wants, and which counts its reads.

use std::sync::{Arc, Mutex};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::watched_stream;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::StreamBytes;

const AT: (u64, u64) = (0x100, 64);

struct Guest {
    bytes: Mutex<Vec<u8>>,
    reads: Mutex<u32>,
    /// What the watch says: "unchanged" (when given a stamp), or not; `None` is unknown.
    unchanged: Option<bool>,
    epoch: Mutex<u64>,
}

impl Guest {
    fn new(unchanged: Option<bool>) -> Self {
        Self {
            bytes: Mutex::new((0..512u32).map(|at| at as u8).collect()),
            reads: Mutex::new(0),
            unchanged,
            epoch: Mutex::new(0),
        }
    }

    fn reads(&self) -> u32 {
        *self.reads.lock().expect("reads")
    }

    fn set(&self, at: usize, value: u8) {
        self.bytes.lock().expect("bytes")[at] = value;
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
        let Some(unchanged) = self.unchanged else {
            return Watched::unknown();
        };
        let mut epoch = self.epoch.lock().expect("epoch");
        *epoch += 1;
        let stamp = Stamp {
            epoch: *epoch,
            layout: 0,
        };
        Watched {
            stamp: Some(stamp),
            unchanged: unchanged && since.is_some(),
        }
    }
}

fn memory_at(guest: &Guest) -> Vec<u8> {
    guest.bytes.lock().expect("bytes")[0x100..0x140].to_vec()
}

#[test]
fn an_unchanged_stream_is_shared_not_read_when_skipping() {
    let (guest, mut pool) = (Guest::new(Some(true)), Pool::default());
    let first = watched_stream((&guest, &mut pool), AT, false).expect("first");
    assert!(matches!(first, StreamBytes::Read(_)));
    assert_eq!(
        (guest.reads(), pool.streams.len()),
        (1, 1),
        "read, then kept"
    );
    let second = watched_stream((&guest, &mut pool), AT, false).expect("second");
    let third = watched_stream((&guest, &mut pool), AT, false).expect("third");
    assert_eq!(guest.reads(), 1, "not read again");
    let (StreamBytes::Kept(second), StreamBytes::Kept(third)) = (&second, &third) else {
        panic!("skipped uses are handed the kept bytes");
    };
    assert!(Arc::ptr_eq(second, third), "shared, not copied");
    assert_eq!(**second, *first);
    assert_eq!(**second, memory_at(&guest));
}

/// A draw handed kept bytes keeps exactly those, also when the range's kept bytes are
/// replaced before its batch is recorded: they are never changed in place.
#[test]
fn kept_bytes_replaced_mid_batch_leave_an_earlier_draws_untouched() {
    let (guest, mut pool) = (Guest::new(Some(true)), Pool::default());
    watched_stream((&guest, &mut pool), AT, false).expect("first");
    let earlier = watched_stream((&guest, &mut pool), AT, false).expect("earlier draw");
    let before = memory_at(&guest);
    guest.set(0x120, 0xee);
    // A checking use reads, finds other bytes and keeps them in the range's place.
    let later = watched_stream((&guest, &mut pool), AT, true).expect("later draw");
    assert_eq!(*later, memory_at(&guest));
    assert!(pool.streams.same(AT, &memory_at(&guest)), "replaced");
    assert!(matches!(earlier, StreamBytes::Kept(_)));
    assert_eq!(
        *earlier, before,
        "the earlier draw's bytes are as they were"
    );
    let next = watched_stream((&guest, &mut pool), AT, false).expect("next draw");
    assert_eq!(
        *next,
        memory_at(&guest),
        "and the next skip gets the new ones"
    );
}

#[test]
fn checking_reads_every_use_and_still_keeps() {
    let (guest, mut pool) = (Guest::new(Some(true)), Pool::default());
    for _ in 0..3 {
        let bytes = watched_stream((&guest, &mut pool), AT, true).expect("read");
        assert_eq!(*bytes, memory_at(&guest));
    }
    assert_eq!(guest.reads(), 3);
    assert_eq!(pool.streams.len(), 1);
}

#[test]
fn a_changed_stream_is_read_and_its_new_bytes_are_kept() {
    let (guest, mut pool) = (Guest::new(Some(false)), Pool::default());
    watched_stream((&guest, &mut pool), AT, false).expect("first");
    guest.set(0x120, 0xee);
    let bytes = watched_stream((&guest, &mut pool), AT, false).expect("second");
    assert_eq!(guest.reads(), 2);
    assert_eq!(*bytes, memory_at(&guest));
    assert!(
        pool.streams.same(AT, &memory_at(&guest)),
        "the new bytes are kept"
    );
}

#[test]
fn memory_that_cannot_say_is_always_read_and_nothing_is_kept() {
    let (guest, mut pool) = (Guest::new(None), Pool::default());
    for _ in 0..2 {
        watched_stream((&guest, &mut pool), AT, false).expect("read");
    }
    assert_eq!(guest.reads(), 2);
    assert_eq!(pool.streams.len(), 0);
}

#[test]
fn another_range_at_the_same_address_is_not_the_kept_one() {
    let (guest, mut pool) = (Guest::new(Some(true)), Pool::default());
    watched_stream((&guest, &mut pool), AT, false).expect("first");
    let longer = watched_stream((&guest, &mut pool), (AT.0, AT.1 + 8), false).expect("longer");
    assert_eq!(guest.reads(), 2);
    assert_eq!(longer.len(), 72);
}

/// Every use's look is timed, and a skipped use's copy of its kept bytes; a read use copies
/// nothing kept.
#[test]
fn looks_and_kept_copies_are_timed() {
    use crate::services::measured::{self, Span};
    let _alone = measured::measuring_alone();
    let (guest, mut pool) = (Guest::new(Some(true)), Pool::default());
    let submit = measured::submit();
    for _ in 0..3 {
        watched_stream((&guest, &mut pool), AT, false).expect("use");
    }
    drop(submit);
    let spans = measured::taken_spans();
    assert_eq!(guest.reads(), 1);
    // No draw's batched look answers these uses: each looks by itself.
    assert_eq!(spans[Span::LoneLooks as usize].0, 3, "a look each");
    assert_eq!(
        spans[Span::KeptStreams as usize].0,
        2,
        "the two skipped uses"
    );
}

#[test]
fn a_full_cache_drops_its_least_used_first() {
    use crate::constants::STREAM_CACHE_BYTES;
    let mut kept = super::KeptStreams::default();
    let quarter = vec![7u8; STREAM_CACHE_BYTES / 4];
    let stamp = Stamp::default();
    for address in 0..4u64 {
        kept.keep((address, quarter.len() as u64), &quarter, false, stamp);
    }
    // Use the first again, so the second is the least used.
    assert!(kept.share((0, quarter.len() as u64), stamp).is_some());
    kept.keep((9, 1), &[1], false, stamp);
    assert!(
        kept.since((0, quarter.len() as u64)).is_some(),
        "used again, kept"
    );
    assert!(
        kept.since((1, quarter.len() as u64)).is_none(),
        "the least used went"
    );
    assert!(kept.since((9, 1)).is_some());
    let too_large = vec![0u8; STREAM_CACHE_BYTES / 4 + 1];
    kept.keep((20, too_large.len() as u64), &too_large, false, stamp);
    assert!(
        kept.since((20, too_large.len() as u64)).is_none(),
        "more than a quarter"
    );
}
