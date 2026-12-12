//! Cut 1: a draw's looks go in one `watch_many`; a use takes a batched answer only for exactly
//! its range and stamp, once; nothing is answered across draws.

#![allow(clippy::expect_used)]

use std::sync::Mutex;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::{LookBatch, answered};

/// Memory that counts single and batched looks and answers each with a new stamp.
#[derive(Default)]
struct Looks {
    single: Mutex<Vec<(u64, u64, Option<Stamp>)>>,
    many: Mutex<Vec<usize>>,
}

impl Looks {
    fn singles(&self) -> usize {
        self.single.lock().expect("looks").len()
    }
    fn batches(&self) -> Vec<usize> {
        self.many.lock().expect("looks").clone()
    }
}

fn answer(epoch: u64) -> Watched {
    Watched {
        stamp: Some(Stamp { epoch, layout: 0 }),
        unchanged: true,
    }
}

impl GuestAccess for Looks {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        unreachable!("looks only")
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("looks only")
    }
    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        self.single
            .lock()
            .expect("looks")
            .push((address, length, since));
        answer(100 + address)
    }
    fn watch_many(&self, looks: &[(u64, u64, Option<Stamp>)]) -> Vec<Watched> {
        self.many.lock().expect("looks").push(looks.len());
        looks.iter().map(|&(address, ..)| answer(address)).collect()
    }
}

fn stamp(epoch: u64) -> Option<Stamp> {
    Some(Stamp { epoch, layout: 0 })
}

#[test]
fn a_batched_answer_is_taken_only_on_an_exact_match_and_once() {
    let (memory, mut batch) = (Looks::default(), LookBatch::default());
    batch.begin();
    batch.batch(&memory, vec![(0x10, 4, stamp(1)), (0x20, 8, None)]);
    assert_eq!(memory.batches(), [2]);
    // Exact range and stamp: the batched answer, once.
    let taken = batch.look(&memory, (0x10, 4, stamp(1)));
    assert_eq!(taken.stamp, stamp(0x10));
    assert_eq!(memory.singles(), 0);
    let again = batch.look(&memory, (0x10, 4, stamp(1)));
    assert_eq!(
        again.stamp,
        stamp(100 + 0x10),
        "used once: a second use looks by itself"
    );
    // Another stamp, or another length, for a batched range: a look of its own.
    let other = batch.look(&memory, (0x20, 8, stamp(9)));
    assert_eq!(other.stamp, stamp(100 + 0x20));
    let longer = batch.look(&memory, (0x20, 16, None));
    assert_eq!(longer.stamp, stamp(100 + 0x20));
    assert_eq!(memory.singles(), 3);
    // An empty draw makes no call.
    batch.begin();
    batch.batch(&memory, Vec::new());
    assert_eq!(memory.batches(), [2]);
}

#[test]
fn answers_never_reach_the_next_draw() {
    let (memory, mut batch) = (Looks::default(), LookBatch::default());
    batch.begin();
    batch.batch(&memory, vec![(0x10, 4, None)]);
    // The next draw asks for the same range and stamp, but the batched answer is gone.
    batch.begin();
    let mine = batch.look(&memory, (0x10, 4, None));
    assert_eq!(mine.stamp, stamp(100 + 0x10), "a look of its own");
    assert_eq!(memory.singles(), 1);
}

/// A look made a stage ahead (`docs/waves/BIND-FL.md`) since an older stamp than the use's:
/// "unchanged since X" at the look's stamp holds for any stamp from X up to before it.
#[test]
fn an_answer_since_an_older_stamp_is_taken_only_when_it_says_as_much() {
    let unchanged = |epoch| Watched {
        stamp: stamp(epoch),
        unchanged: true,
    };
    let changed = |epoch| Watched {
        stamp: stamp(epoch),
        unchanged: false,
    };
    let at = |since| (0x10, 4, since);
    // Since 3, unchanged at 9: so since 5 too, and since 3 itself.
    assert_eq!(
        answered(at(stamp(3)), unchanged(9), at(stamp(5))),
        Some(unchanged(9))
    );
    assert_eq!(
        answered(at(stamp(3)), unchanged(9), at(stamp(3))),
        Some(unchanged(9))
    );
    // Not since a stamp before the look's, nor one made at or after the look.
    assert_eq!(answered(at(stamp(3)), unchanged(9), at(stamp(2))), None);
    assert_eq!(answered(at(stamp(3)), unchanged(9), at(stamp(9))), None);
    assert_eq!(answered(at(stamp(3)), unchanged(9), at(stamp(12))), None);
    // A change since 3 says nothing of 5; a look since nothing says nothing of 5.
    assert_eq!(answered(at(stamp(3)), changed(9), at(stamp(5))), None);
    assert_eq!(answered(at(None), changed(9), at(stamp(5))), None);
    // Another layout: a mapping changed between the two stamps.
    let moved = Some(Stamp {
        epoch: 5,
        layout: 1,
    });
    assert_eq!(answered(at(stamp(3)), unchanged(9), at(moved)), None);
    // A use since nothing takes any answer's stamp, never "unchanged".
    assert_eq!(
        answered(at(stamp(3)), unchanged(9), at(None)),
        Some(changed(9))
    );
    // Another range: never.
    assert_eq!(
        answered(at(stamp(3)), unchanged(9), (0x10, 8, stamp(5))),
        None
    );
}

#[test]
fn a_use_takes_an_older_answer_for_its_range_once_and_looks_otherwise() {
    let (memory, mut batch) = (Looks::default(), LookBatch::default());
    batch.begin();
    // The batch answers "unchanged" at the address's stamp (0x20 here).
    batch.put(vec![(
        (0x20, 4, stamp(3)),
        Watched {
            stamp: stamp(0x20),
            unchanged: true,
        },
    )]);
    let taken = batch.look(&memory, (0x20, 4, stamp(7)));
    assert_eq!((taken.stamp, taken.unchanged), (stamp(0x20), true));
    assert_eq!(memory.singles(), 0);
    let again = batch.look(&memory, (0x20, 4, stamp(7)));
    assert_eq!(again.stamp, stamp(100 + 0x20), "taken once");
    assert_eq!(memory.singles(), 1);
}
