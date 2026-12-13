#![allow(clippy::expect_used)]

//! Thread-local observations of the operation sites, only in the lib test binary.
//! Count the batch's nonempty `found` allocation, not unrelated allocator traffic.
use std::cell::Cell;
use std::sync::Arc;

use os::watch::Stamp;

use super::tests::{A, C, key};
use super::{Error, Held, Shared, lock, reuse, single_use};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Counts {
    pub hits: usize,
    pub vectors: usize,
    pub locks: usize,
    pub comparisons: usize,
    pub bytes: usize,
}

thread_local! {
    static COUNTS: Cell<Counts> = Cell::default();
}

pub(super) fn take() -> Counts {
    COUNTS.with(Cell::take)
}

pub(super) fn hit() {
    update(|n| n.hits += 1);
}

pub(super) fn locked() {
    update(|n| n.locks += 1);
}

pub(super) fn allocated(capacity: usize) {
    update(|n| n.vectors += usize::from(capacity != 0));
}

pub(super) fn compared(bytes: usize) {
    update(|n| {
        n.comparisons += 1;
        n.bytes += bytes;
    });
}

fn update(change: impl FnOnce(&mut Counts)) {
    let mut n = COUNTS.get();
    change(&mut n);
    COUNTS.set(n);
}

#[test]
fn release_failure_precedes_accounting_and_over_limit_defers_everything() {
    let mut uses = 41;
    let calls = Cell::new(0);
    let fail = || {
        calls.set(calls.get() + 1);
        Err(Error::Driver("upload fence".into()))
    };
    take();
    assert!(!single_use(65, 64, &mut uses, fail).expect("batch"));
    assert_eq!(calls.get(), 0);
    for size in [63, 64] {
        let err = single_use(size, 64, &mut uses, fail).expect_err("stop before use");
        assert!(matches!(err, Error::Driver(text) if text == "upload fence"));
    }
    assert_eq!(calls.get(), 2);
    assert_eq!(uses, 41);
    assert_eq!(take(), Counts::default());
}

fn entry(image: &Arc<u8>, used: u64) -> Held<u8> {
    Held {
        image: Arc::clone(image),
        source: Arc::from([*image.as_ref(); 16]),
        stamp: None,
        used,
    }
}

/// Image ownership is real Arc identity, with CPU payloads. The reference is the
/// successful kept-only branch of images(), including the under-limit room check.
#[test]
fn kept_texture_matches_the_single_batch_across_replacement_and_eviction() {
    let old = Arc::new(7);
    let replacement = Arc::new(7); // Same contents, different image.
    let other = Arc::new(8);
    let stamp = Some(Stamp {
        epoch: 5,
        layout: 3,
    });
    let run = |fast| {
        let shared = Shared::default();
        let mut uses = 2;
        let mut releases = 0;
        let mut history = Vec::new();
        let mut total = Counts::default();
        let mut call = |image: &Arc<u8>, next, size| {
            take();
            let mut release = || {
                releases += 1;
                Ok::<_, Error>(())
            };
            let result = if fast && single_use(size, 64, &mut uses, &mut release).expect("release")
            {
                reuse(&shared, &key(A), next, uses, image, 16)
            } else {
                release().expect("original release");
                let mut found = Vec::with_capacity(1);
                allocated(found.capacity());
                uses += 1;
                compared(16);
                if let Some(held) = lock(&shared).get_mut(&key(A))
                    && Arc::ptr_eq(&held.image, image)
                {
                    held.stamp = next;
                    held.used = uses;
                }
                found.push(Some(Arc::clone(image)));
                drop(lock(&shared)); // make_room: bytes <= limit
                let made: Option<Vec<_>> = found.into_iter().collect();
                made.expect("batch").pop().expect("one image")
            };
            assert!(Arc::ptr_eq(image, &result));
            let counts = take();
            total.hits += counts.hits;
            total.locks += counts.locks;
            total.vectors += counts.vectors;
            total.comparisons += counts.comparisons;
            total.bytes += counts.bytes;
            let map = lock(&shared);
            let current = map
                .get(&key(A))
                .map(|v| (Arc::ptr_eq(&v.image, &old), v.stamp, v.used));
            let oldest = map
                .iter()
                .min_by_key(|(_, v)| v.used)
                .map(|(k, _)| k.address);
            history.push((current, oldest));
        };
        lock(&shared).insert(key(A), entry(&old, 1));
        lock(&shared).insert(key(C), entry(&other, 2));
        call(&old, stamp, 64);
        lock(&shared).insert(key(A), entry(&replacement, 4));
        call(&old, stamp, 64);
        call(&replacement, stamp, 64);
        call(&replacement, None, 64);
        lock(&shared).remove(&key(A));
        call(&old, stamp, 32);
        assert_eq!((releases, uses), (5, 7));
        assert_eq!(history[0], (Some((true, stamp, 3)), Some(C)));
        assert_eq!(history[1].0, Some((false, None, 4)));
        assert_eq!(history[3].0, Some((false, None, 6)));
        assert_eq!(history[4].0, None);
        assert_eq!((total.comparisons, total.bytes), (5, 80));
        (history, total)
    };
    let (reference, a) = run(false);
    let (candidate, b) = run(true);
    assert_eq!(candidate, reference);
    assert_eq!((a.hits, a.vectors, a.locks), (0, 5, 10));
    assert_eq!((b.hits, b.vectors, b.locks), (5, 0, 5));
    assert_eq!(Arc::strong_count(&old), 1);
    assert_eq!(Arc::strong_count(&replacement), 1);
}
