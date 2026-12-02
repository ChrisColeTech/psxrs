#![allow(clippy::expect_used)]

use std::sync::Arc;

use super::{DrawMemory, LEAST_BYTES, Place};
use crate::constants::{KEPT_DRAW_BYTES, PHYSICAL_DEVICE_INDEX};
use crate::services::platform::context::Context;

fn memory() -> Option<DrawMemory> {
    std::env::var_os("PSXRS_VULKAN")?;
    let context = Arc::new(Context::create(PHYSICAL_DEVICE_INDEX).expect("device"));
    Some(DrawMemory::create(&context))
}

/// Puts a draw's pieces in, each checked to be aligned and to hold its bytes.
fn put(memory: &mut DrawMemory, pieces: &[&[u8]]) -> Vec<Place> {
    let lengths = pieces.iter().map(|piece| piece.len());
    memory.begin(lengths).expect("begin");
    let put = |piece: &&[u8]| {
        let place = memory.put(piece).expect("put");
        assert_eq!(place.offset % memory.alignment, 0);
        assert_eq!(place.size, (piece.len() as u64).max(1));
        place
    };
    pieces.iter().map(put).collect()
}

fn held<'a>(memory: &'a DrawMemory, place: &Place) -> &'a [u8] {
    let mut buffers = memory.buffers.iter();
    let buffer = buffers.find(|held| held.buffer == place.buffer);
    let start = place.offset as usize;
    &buffer.expect("its buffer").bytes()[start..start + place.size as usize]
}

/// Opt-in (`PSXRS_VULKAN=1`): no draw's place is another's until `restart`, over several
/// buffers, and every draw's bytes are still there. Each draw's are in one buffer. After
/// `restart` the same places come again, and bytes nobody counted are refused.
#[test]
fn places_are_used_once_until_restart() {
    let Some(mut memory) = memory() else { return };
    assert!(memory.put(&[1]).is_err(), "nothing was begun");
    let least = LEAST_BYTES as usize;
    let mut first = None;
    for _ in 0..3 {
        let mut placed: Vec<(Place, u8)> = Vec::new();
        for value in 0..20 {
            let large = vec![value; least / 5];
            let places = put(&mut memory, &[&[value; 5], &large, &[value; 300]]);
            assert!(places.iter().all(|it| it.buffer == places[0].buffer));
            placed.extend(places.into_iter().map(|place| (place, value)));
        }
        assert!(memory.current >= 4, "several buffers");
        for (index, (place, value)) in placed.iter().enumerate() {
            let bytes = held(&memory, place);
            assert!(bytes.iter().all(|byte| byte == value), "draw {value}");
            for (other, _) in &placed[..index] {
                let apart = place.buffer != other.buffer
                    || place.offset >= other.offset + other.size
                    || other.offset >= place.offset + place.size;
                assert!(apart, "{place:?} is in {other:?}");
            }
        }
        assert_eq!(*first.get_or_insert(placed.clone()), placed);
        memory.restart();
    }
    put(&mut memory, &[&[]]);
    assert!(memory.put(&vec![4; least]).is_err(), "not counted");
}

/// Opt-in (`PSXRS_VULKAN=1`): a draw larger than any buffer gets one of its own, rounded up
/// to a power of two, and only so many bytes of buffers are kept.
#[test]
fn large_draws_grow_and_few_bytes_are_kept() {
    let Some(mut memory) = memory() else { return };
    put(&mut memory, &[&[1]]);
    let large = vec![5; LEAST_BYTES as usize + 1];
    let [place] = put(&mut memory, &[&large])[..] else {
        panic!("one place")
    };
    assert_eq!((place.offset, place.size), (0, LEAST_BYTES + 1));
    assert_eq!(memory.buffers[1].size, LEAST_BYTES * 2);
    for _ in 0..2 {
        let half = (KEPT_DRAW_BYTES / 2) as usize;
        memory.begin([half + 1].into_iter()).expect("begin");
        memory.used = memory.buffers[memory.current].size;
    }
    assert_eq!(memory.buffers.len(), 4);
    memory.restart();
    let sizes: Vec<u64> = memory.buffers.iter().map(|held| held.size).collect();
    assert_eq!(sizes, [LEAST_BYTES, LEAST_BYTES * 2]);
}
