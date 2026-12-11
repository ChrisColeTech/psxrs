//! A changed surface is brought up to date from its written pages alone; what memory can't
//! place is read whole, and a failed read leaves nothing half-new behind.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::super::Texture;
use super::{Reread, TexelCache, reread};

const AT: u64 = 0x1000;
const BYTES: u64 = 64;
const PAGE: u64 = 16;

/// Guest memory in 16-byte pages, each with the epoch of its last write.
struct Guest {
    bytes: Mutex<Vec<u8>>,
    pages: Mutex<Vec<u64>>,
    epoch: AtomicU64,
    read: AtomicU64,
    placed: AtomicBool,
    refused: AtomicBool,
}

impl Guest {
    fn new() -> Self {
        Self {
            bytes: Mutex::new((0..BYTES as u8).collect()),
            pages: Mutex::new(vec![1; (BYTES / PAGE) as usize]),
            epoch: AtomicU64::new(1),
            read: AtomicU64::new(0),
            placed: AtomicBool::new(true),
            refused: AtomicBool::new(false),
        }
    }

    /// Writes `value` at byte `at`.
    fn write_at(&self, at: usize, value: u8) {
        let epoch = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        self.bytes.lock().expect("bytes")[at] = value;
        self.pages.lock().expect("pages")[at / PAGE as usize] = epoch;
    }

    fn stamp(&self) -> Stamp {
        Stamp {
            epoch: self.epoch.load(Ordering::SeqCst),
            layout: 1,
        }
    }

    fn read_bytes(&self) -> u64 {
        self.read.swap(0, Ordering::SeqCst)
    }
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        if self.refused.load(Ordering::SeqCst) {
            return Err(RegistryError::new("test", "texels", "read refused"));
        }
        self.read.fetch_add(out.len() as u64, Ordering::SeqCst);
        let from = (address - AT) as usize;
        out.copy_from_slice(&self.bytes.lock().expect("bytes")[from..from + out.len()]);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("the cache never writes guest memory")
    }

    fn watch(&self, _: u64, _: u64, since: Option<Stamp>) -> Watched {
        let stamp = self.stamp();
        Watched {
            stamp: Some(stamp),
            unchanged: since == Some(stamp),
        }
    }

    fn written_since(&self, address: u64, length: u64, since: Stamp) -> Option<Vec<(u64, u64)>> {
        assert_eq!((address, length), (AT, BYTES));
        if !self.placed.load(Ordering::SeqCst) {
            return None;
        }
        let pages = self.pages.lock().expect("pages");
        let written = pages
            .iter()
            .enumerate()
            .filter(|(_, at)| **at > since.epoch);
        Some(
            written
                .map(|(page, _)| (AT + page as u64 * PAGE, PAGE))
                .collect(),
        )
    }
}

fn texture() -> Texture {
    Texture::from_words([
        (AT >> 8) as u32,
        10 << 20,
        3 | 3 << 14,
        0xfac | 9 << 28,
        3 << 13,
        0,
        0,
        0,
    ])
}

fn levels(cache: &mut TexelCache, guest: &Guest) -> std::sync::Arc<Vec<Vec<u8>>> {
    cache
        .levels_checked(&texture(), BYTES, guest, false)
        .expect("levels")
}

#[test]
fn only_the_written_ranges_are_read_again_and_differing_bytes_land_in_the_kept_ones() {
    let guest = Guest::new();
    let since = guest.stamp();
    let mut raw: Vec<u8> = (0..BYTES as u8).collect();
    guest.write_at(17, 99);
    guest.write_at(50, 50);
    let found = reread(&mut raw, &guest, AT, since).expect("read");
    let (differ, read) = (true, 2 * PAGE);
    assert_eq!(found, Some(Reread { differ, read }));
    assert_eq!((raw[17], raw[50], raw[16]), (99, 50, 16));
    assert_eq!(guest.read_bytes(), 2 * PAGE);
}

#[test]
fn a_page_written_with_the_same_bytes_keeps_the_levels_and_reads_one_page() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    let first = levels(&mut cache, &guest);
    assert_eq!(guest.read_bytes(), BYTES);
    guest.write_at(40, 40);
    let second = levels(&mut cache, &guest);
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(guest.read_bytes(), PAGE, "one page, not the surface");
    // The new look is kept: nothing written since, nothing read.
    let third = levels(&mut cache, &guest);
    assert!(std::sync::Arc::ptr_eq(&first, &third));
    assert_eq!(guest.read_bytes(), 0);
}

#[test]
fn a_page_written_with_new_bytes_makes_new_levels_from_one_page_read() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    let first = levels(&mut cache, &guest);
    guest.read_bytes();
    guest.write_at(0, 91);
    let second = levels(&mut cache, &guest);
    assert_eq!((first[0][0], second[0][0]), (0, 91));
    assert_eq!(guest.read_bytes(), PAGE);
    guest.write_at(1, 92);
    let third = levels(&mut cache, &guest);
    assert_eq!(
        (third[0][0], third[0][1]),
        (91, 92),
        "the first change is kept"
    );
}

#[test]
fn memory_that_cannot_place_its_writes_is_read_whole() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    levels(&mut cache, &guest);
    guest.read_bytes();
    guest.placed.store(false, Ordering::SeqCst);
    guest.write_at(3, 77);
    assert_eq!(levels(&mut cache, &guest)[0][3], 77);
    assert_eq!(guest.read_bytes(), BYTES);
}

#[test]
fn a_failed_reread_lets_the_entry_go_and_the_next_use_reads_whole() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    levels(&mut cache, &guest);
    guest.write_at(5, 55);
    guest.refused.store(true, Ordering::SeqCst);
    assert!(
        cache
            .levels_checked(&texture(), BYTES, &guest, false)
            .is_err()
    );
    assert_eq!(cache.bytes, 0, "nothing half-new is kept");
    guest.refused.store(false, Ordering::SeqCst);
    guest.read_bytes();
    assert_eq!(levels(&mut cache, &guest)[0][5], 55);
    assert_eq!(guest.read_bytes(), BYTES);
}
