#![allow(clippy::expect_used)]

use std::sync::Arc;

use ash::vk;

use super::{DrawMemory, Place};
use crate::constants::{DRAW_CHUNK_BYTES, KEPT_DRAW_BYTES, PHYSICAL_DEVICE_INDEX};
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

fn sizes(memory: &DrawMemory) -> Vec<u64> {
    memory.buffers.iter().map(|held| held.size).collect()
}

fn handles(memory: &DrawMemory) -> Vec<vk::Buffer> {
    memory.buffers.iter().map(|held| held.buffer).collect()
}

/// Opt-in (`PSXRS_VULKAN=1`): no draw's place is another's until `restart`, over several
/// buffers, and every draw's bytes are still there. Each draw's are in one buffer. After
/// `restart` the same places come again, and bytes nobody counted are refused.
#[test]
fn places_are_used_once_until_restart() {
    let Some(mut memory) = memory() else { return };
    assert!(memory.put(&[1]).is_err(), "nothing was begun");
    let chunk = DRAW_CHUNK_BYTES as usize;
    let mut first = None;
    for _ in 0..3 {
        let mut placed: Vec<(Place, u8)> = Vec::new();
        for value in 0..20 {
            let large = vec![value; chunk / 5];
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
    assert!(memory.put(&vec![4; chunk]).is_err(), "not counted");
}

/// Opt-in (`PSXRS_VULKAN=1`): a draw larger than a chunk gets a buffer of its own, rounded up
/// to a power of two. After a batch, buffers past `KEPT_DRAW_BYTES` are freed, last first.
#[test]
fn large_draws_grow_and_the_kept_bytes_are_bounded() {
    let Some(mut memory) = memory() else { return };
    put(&mut memory, &[&[1]]);
    let large = vec![5; DRAW_CHUNK_BYTES as usize + 1];
    let [place] = put(&mut memory, &[&large])[..] else {
        panic!("one place")
    };
    assert_eq!((place.offset, place.size), (0, DRAW_CHUNK_BYTES + 1));
    assert_eq!(sizes(&memory), [DRAW_CHUNK_BYTES, DRAW_CHUNK_BYTES * 2]);
    for _ in 0..2 {
        // Room counted and taken, with nothing written: four chunks each.
        let three = (DRAW_CHUNK_BYTES * 3) as usize + 1;
        memory.begin([three].into_iter()).expect("begin");
        memory.used = memory.buffers[memory.current].size;
    }
    let total: u64 = sizes(&memory).iter().sum();
    assert!(total > KEPT_DRAW_BYTES, "{total}");
    memory.restart();
    let chunks = [1, 2, 4].map(|count| DRAW_CHUNK_BYTES * count);
    assert_eq!(sizes(&memory), chunks);
}

/// Opt-in (`PSXRS_VULKAN=1`): a batch that needs more than 64 MB keeps its buffers, so the next
/// batch of the same size makes none.
#[test]
fn a_batch_the_size_of_the_last_makes_no_buffer() {
    let Some(mut memory) = memory() else { return };
    let draw = vec![7; 5 << 19];
    let batch = |memory: &mut DrawMemory| {
        for _ in 0..40 {
            put(memory, &[&draw]);
        }
    };
    batch(&mut memory);
    let total: u64 = sizes(&memory).iter().sum();
    assert!(total > 64 << 20, "{total}");
    memory.restart();
    let kept = handles(&memory);
    batch(&mut memory);
    assert_eq!(handles(&memory), kept, "a new buffer");
    memory.restart();
    assert_eq!(handles(&memory), kept);
}

/// Opt-in (`PSXRS_VULKAN=1`, `--nocapture`): prints where a draw buffer's memory is, and a
/// texture image's (made with `textures.rs`'s usage), and every memory type of the device.
/// BATCH.md, W-BATCH: whether a draw's data crosses the bus each time the device reads it.
#[test]
fn where_draw_memory_and_textures_are() {
    use crate::services::platform::resources::{Image, is_device_local, memory_place};
    let Some(mut memory) = memory() else { return };
    put(&mut memory, &[&[1; 64]]);
    let context = Arc::clone(&memory.context);
    let types = &context.memory;
    let drawn = memory.buffers[0].memory_type;
    let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
    let (format, color) = (vk::Format::R8G8B8A8_UNORM, vk::ImageAspectFlags::COLOR);
    let extent = vk::Extent2D {
        width: 256,
        height: 256,
    };
    let texture = Image::create(&context, format, extent, usage, color).expect("image");
    println!("memory place: draw buffers {}", memory_place(types, drawn));
    println!(
        "memory place: textures {}",
        memory_place(types, texture.memory_type)
    );
    for index in 0..types.memory_type_count {
        println!("memory place: {}", memory_place(types, index));
    }
    assert!(is_device_local(types, texture.memory_type));
}
