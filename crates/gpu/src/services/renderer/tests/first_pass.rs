//! The looking stage's first pass (`docs/waves/BIND-FL.md`): it looks since the stamps of its
//! own last answers, hands each draw's answers on whole and keeps none of them, and finds the
//! ends of index bytes the reads have kept.

#![allow(clippy::expect_used)]

use std::sync::atomic::{AtomicU64, Ordering};

use ash::vk;
use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::{FirstPass, IndexEnds, Kept, Looking};

/// Memory that answers each batched look "unchanged" with a new stamp.
#[derive(Default)]
struct Memory(AtomicU64);

impl GuestAccess for Memory {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        unreachable!("looks only")
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("looks only")
    }
    fn watch_many(&self, looks: &[(u64, u64, Option<Stamp>)]) -> Vec<Watched> {
        let answer = |_| Watched {
            stamp: Some(Stamp {
                epoch: self.0.fetch_add(1, Ordering::SeqCst) + 10,
                layout: 0,
            }),
            unchanged: true,
        };
        looks.iter().map(answer).collect()
    }
}

const STREAM: (u64, u64) = (0x1000, 0x40);
const BUFFER: (u64, u64) = (0x2000, 0x80);

/// One draw's first pass: a stream and a buffer looked since what the stage has for them.
fn draw(looking: &mut Looking, memory: &Memory) -> Vec<(u64, u64, Option<Stamp>)> {
    looking.begin();
    let looks = vec![
        (STREAM.0, STREAM.1, looking.since(Kept::Streams, STREAM)),
        (BUFFER.0, BUFFER.1, looking.since(Kept::Buffers, BUFFER)),
    ];
    looking.batch(memory, looks.clone());
    let looked = looking.looked();
    let made: Vec<_> = looked.answers.iter().map(|(look, _)| *look).collect();
    assert_eq!(made, looks, "the draw's answers are handed on whole");
    looks
}

#[test]
fn each_draw_looks_since_the_stamps_of_the_last_answers() {
    let (mut looking, memory) = (Looking::default(), Memory::default());
    let first = draw(&mut looking, &memory);
    assert_eq!(first, [(0x1000, 0x40, None), (0x2000, 0x80, None)]);
    let second = draw(&mut looking, &memory);
    let stamp = |epoch| Some(Stamp { epoch, layout: 0 });
    assert_eq!(
        second,
        [(0x1000, 0x40, stamp(10)), (0x2000, 0x80, stamp(11))]
    );
    let third = draw(&mut looking, &memory);
    assert_eq!(
        third,
        [(0x1000, 0x40, stamp(12)), (0x2000, 0x80, stamp(13))]
    );
    // Taken: nothing of a draw's answers is left for the next one.
    looking.begin();
    assert!(looking.looked().answers.is_empty());
}

#[test]
fn the_ends_the_reads_kept_are_found_for_the_same_range_and_width() {
    let mut looking = Looking::default();
    let at = (0x8000, 0x60);
    assert_eq!(looking.index_ends(at, vk::IndexType::UINT16), None);
    IndexEnds::kept(&looking.ends, at, vk::IndexType::UINT16, Some((2, 9)));
    assert_eq!(
        looking.index_ends(at, vk::IndexType::UINT16),
        Some(Some((2, 9)))
    );
    assert_eq!(looking.index_ends(at, vk::IndexType::UINT32), None);
    assert_eq!(
        looking.index_ends((0x8000, 0x62), vk::IndexType::UINT16),
        None
    );
}
