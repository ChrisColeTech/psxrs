//! An image's allocation is kept when the image goes and given to the next image that needs
//! as much of the same type (`memory_pool.rs`); what does not fit is the caller's to free.

use ash::vk::{self, Handle};

use super::{KEPT_ALLOCATIONS, KEPT_BYTES, MemoryPool};

fn memory(raw: u64) -> vk::DeviceMemory {
    vk::DeviceMemory::from_raw(raw)
}

#[test]
fn a_kept_allocation_goes_to_an_image_of_the_same_type_and_size_once() {
    let pool = MemoryPool::default();
    assert_eq!(pool.take(1, 0x80_0000), None);
    assert_eq!(pool.give(1, 0x80_0000, memory(7)), None);
    // Another size, or the same size in another type, is not it.
    assert_eq!(pool.take(1, 0x40_0000), None);
    assert_eq!(pool.take(2, 0x80_0000), None);
    assert_eq!(pool.take(1, 0x80_0000), Some(memory(7)));
    assert_eq!(pool.take(1, 0x80_0000), None);
}

#[test]
fn what_the_pool_has_no_room_for_is_given_back_to_be_freed() {
    let pool = MemoryPool::default();
    let half = KEPT_BYTES / 2;
    assert_eq!(pool.give(1, half, memory(1)), None);
    assert_eq!(pool.give(1, half, memory(2)), None);
    assert_eq!(pool.give(1, 4096, memory(3)), Some(memory(3)));
    // Room again once one is taken.
    assert_eq!(pool.take(1, half), Some(memory(2)));
    assert_eq!(pool.give(1, 4096, memory(3)), None);
    let pool = MemoryPool::default();
    for raw in 0..KEPT_ALLOCATIONS as u64 {
        assert_eq!(pool.give(1, 4096, memory(raw + 1)), None);
    }
    assert_eq!(pool.give(1, 4096, memory(999)), Some(memory(999)));
}

#[test]
fn draining_gives_every_kept_allocation_and_leaves_none() {
    let pool = MemoryPool::default();
    pool.give(1, 4096, memory(1));
    pool.give(2, 8192, memory(2));
    let mut all = pool.drain();
    all.sort_by_key(|it| it.as_raw());
    assert_eq!(all, [memory(1), memory(2)]);
    assert_eq!(pool.take(1, 4096), None);
    assert!(pool.drain().is_empty());
}
