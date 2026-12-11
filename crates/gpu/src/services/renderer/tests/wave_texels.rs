//! Cache reuse is justified by the watch; unknown memory still compares and errors stay errors.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::{TexelCache, Texture};

const AT: u64 = 0x1000;
const BYTES: u64 = 64;

struct Guest {
    bytes: Mutex<Vec<u8>>,
    epoch: AtomicU64,
    layout: AtomicU64,
    reads: AtomicUsize,
    unknown: AtomicBool,
    refused: AtomicBool,
    lie: AtomicBool,
}

impl Guest {
    fn new() -> Self {
        Self {
            bytes: Mutex::new((0..BYTES as u8).collect()),
            epoch: AtomicU64::new(1),
            layout: AtomicU64::new(1),
            reads: AtomicUsize::new(0),
            unknown: AtomicBool::new(false),
            refused: AtomicBool::new(false),
            lie: AtomicBool::new(false),
        }
    }

    fn change(&self, value: u8) {
        self.bytes.lock().expect("bytes")[0] = value;
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        assert_eq!(address, AT);
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.refused.load(Ordering::SeqCst) {
            return Err(RegistryError::new("test", "texels", "read refused"));
        }
        out.copy_from_slice(&self.bytes.lock().expect("bytes")[..out.len()]);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("the cache never writes guest memory")
    }

    fn watch(&self, address: u64, count: u64, since: Option<Stamp>) -> Watched {
        assert_eq!(address, AT);
        assert!(count <= BYTES);
        if self.unknown.load(Ordering::SeqCst) {
            return Watched::unknown();
        }
        let stamp = Stamp {
            epoch: self.epoch.load(Ordering::SeqCst),
            layout: self.layout.load(Ordering::SeqCst),
        };
        Watched {
            stamp: Some(stamp),
            unchanged: since == Some(stamp) || self.lie.load(Ordering::SeqCst),
        }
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

#[test]
fn unchanged_compute_texels_reuse_the_image_without_a_guest_read() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    let first = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("first");
    let second = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("hit");
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(first[0][0], 0);
    assert_eq!(guest.reads(), 1);
}

#[test]
fn changed_bytes_and_mapping_epochs_force_reads_and_preserve_old_images() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    let first = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("first");
    guest.change(91);
    let second = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("changed");
    assert_eq!((first[0][0], second[0][0]), (0, 91));
    assert!(!std::sync::Arc::ptr_eq(&first, &second));
    // A mapping change with equal bytes still reads, then may keep the same device image.
    guest.layout.fetch_add(1, Ordering::SeqCst);
    let third = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("remapped");
    assert!(std::sync::Arc::ptr_eq(&second, &third));
    assert_eq!(guest.reads(), 3);
}

#[test]
fn unknown_watch_never_skips_and_must_establish_a_stamp_before_reuse() {
    let guest = Guest::new();
    guest.unknown.store(true, Ordering::SeqCst);
    let mut cache = TexelCache::default();
    cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("first");
    guest.change(17);
    let changed = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("unknown");
    assert_eq!(changed[0][0], 17);
    guest.unknown.store(false, Ordering::SeqCst);
    guest.lie.store(true, Ordering::SeqCst);
    cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("establish stamp");
    assert_eq!(
        guest.reads(),
        3,
        "a prior unknown entry has no proof to reuse"
    );
}

#[test]
fn checking_reads_unchanged_entries_and_refuses_a_false_unchanged_answer() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    cache
        .levels_checked(&texture(), BYTES, &guest, true)
        .expect("first");
    cache
        .levels_checked(&texture(), BYTES, &guest, true)
        .expect("checked hit");
    assert_eq!(guest.reads(), 2);
    guest.change(59);
    guest.lie.store(true, Ordering::SeqCst);
    let error = cache
        .levels_checked(&texture(), BYTES, &guest, true)
        .expect_err("bad watch");
    assert!(
        error
            .to_string()
            .contains("compute texel write-watch disagreement"),
        "{error}"
    );
}

#[test]
fn a_failed_read_does_not_publish_the_new_stamp_or_partial_bytes() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    let first = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("first");
    guest.change(33);
    guest.refused.store(true, Ordering::SeqCst);
    assert!(
        cache
            .levels_checked(&texture(), BYTES, &guest, false)
            .is_err()
    );
    guest.refused.store(false, Ordering::SeqCst);
    let next = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("retry read");
    assert_eq!((first[0][0], next[0][0]), (0, 33));
    assert_eq!(guest.reads(), 3);
}

#[test]
fn a_short_surface_cannot_reuse_an_existing_full_entry() {
    let guest = Guest::new();
    let mut cache = TexelCache::default();
    let first = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("first");
    assert!(
        cache
            .levels_checked(&texture(), BYTES - 1, &guest, false)
            .is_err()
    );
    let next = cache
        .levels_checked(&texture(), BYTES, &guest, false)
        .expect("original entry still valid");
    assert!(std::sync::Arc::ptr_eq(&first, &next));
    assert_eq!(
        guest.reads(),
        2,
        "short input is read and rejected, not a cached success"
    );
}
