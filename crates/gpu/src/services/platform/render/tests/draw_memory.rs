#![allow(clippy::expect_used)]

use std::sync::Arc;

use super::{DrawMemory, LEAST_BYTES};
use crate::constants::PHYSICAL_DEVICE_INDEX;
use crate::services::platform::context::Context;

/// Opt-in (`PSXRS_VULKAN=1`): a draw's places are aligned, apart from each other and hold
/// their bytes; the next draw starts again in the same buffer, a larger one gets a larger
/// buffer, and bytes nobody counted are refused.
#[test]
fn every_draw_starts_again_in_one_buffer() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create(PHYSICAL_DEVICE_INDEX).expect("device"));
    let mut memory = DrawMemory::create(&context);
    let alignment = memory.alignment;
    assert!(memory.put(&[1]).is_err(), "nothing was begun");
    let pieces: [&[u8]; 4] = [&[1; 5], &[], &[2; 300], &[3; 16]];
    let mut first = None;
    for _ in 0..3 {
        let lengths = pieces.iter().map(|piece| piece.len());
        memory.begin(lengths).expect("begin");
        let places = pieces.map(|piece| memory.put(piece).expect("put"));
        let mut end = 0;
        for (place, piece) in places.iter().zip(pieces) {
            assert!(place.offset >= end && place.offset % alignment == 0);
            assert_eq!(place.size, (piece.len() as u64).max(1));
            end = place.offset + place.size;
            let held = memory.buffer.as_ref().expect("a buffer");
            let start = place.offset as usize;
            assert_eq!(held.bytes()[start..start + piece.len()], *piece);
        }
        // The same places in the same buffer, every time.
        assert_eq!(*first.get_or_insert(places), places);
    }
    let least = LEAST_BYTES as usize;
    assert!(memory.put(&vec![4; least]).is_err(), "not counted");
    memory.begin([least + 1].into_iter()).expect("begin");
    let large = memory.put(&vec![5; least + 1]).expect("put");
    assert_eq!((large.offset, large.size), (0, LEAST_BYTES + 1));
    let size = memory.buffer.as_ref().expect("a buffer").size;
    assert_eq!(size, LEAST_BYTES * 2, "grown to a power of two");
}
