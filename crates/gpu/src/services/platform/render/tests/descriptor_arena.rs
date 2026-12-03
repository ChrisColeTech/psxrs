#![allow(clippy::expect_used)]
#[path = "descriptor_fake.rs"]
mod fake;
use super::{Capacity, DescriptorArena};
use ash::vk::{self, Handle};
use fake::Fake;
use std::collections::HashSet;
use std::sync::Arc;

fn fixture() -> (DescriptorArena, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    (DescriptorArena::with_device(fake.clone()), fake)
}
fn layouts(count: usize) -> Vec<vk::DescriptorSetLayout> {
    (1..=count)
        .map(|id| vk::DescriptorSetLayout::from_raw(id as u64))
        .collect()
}
fn need(sets: usize, descriptors: u32) -> Capacity {
    let mut needed = Capacity::new(sets).expect("sets");
    for kind in super::super::descriptor_capacity::KINDS {
        needed.add(kind, descriptors).expect("kind");
    }
    needed
}

#[test]
fn descriptor_128_draw_batches_reuse_pools_and_allocate_both_stages_once() {
    let (mut arena, device) = fixture();
    for epoch in 1..=3 {
        let mut live = Vec::new();
        let mut unique = HashSet::new();
        for _ in 0..128 {
            let allocated = arena.allocate(&layouts(2), need(2, 64)).expect("draw");
            for set in &allocated.sets {
                assert!(unique.insert(set.as_raw()));
            }
            live.push(allocated);
        }
        assert_eq!(unique.len(), 256);
        arena.submitted().expect("submitted");
        assert!(arena.reset().is_err(), "pending and live");
        arena.completed().expect("fence completed");
        assert!(arena.reset().is_err(), "leases still alive");
        drop(live);
        arena.reset().expect("recycle");
        assert_eq!(arena.epoch, epoch);
        assert_eq!(arena.counts.created, 1);
        assert_eq!(arena.counts.destroyed, 0);
        assert_eq!(arena.counts.allocations, epoch * 128);
    }
    drop(arena);
    let state = device.0.lock().expect("state");
    assert_eq!(
        (state.created, state.destroyed, state.allocations),
        (1, 1, 384)
    );
}

#[test]
fn descriptor_reset_before_fence_is_refused_even_after_early_lease_drop() {
    let (mut arena, device) = fixture();
    let allocation = arena.allocate(&layouts(1), need(1, 1)).expect("allocated");
    arena.submitted().expect("sent");
    drop(allocation);
    assert!(arena.reset().is_err(), "no proof of completion");
    assert_eq!(device.0.lock().expect("state").resets, 0);
    assert!(arena.allocate(&layouts(1), need(1, 1)).is_err());
    arena.completed().expect("fence");
    arena.reset().expect("safe now");
}

#[test]
fn descriptor_empty_one_stage_exact_capacity_and_oversize_are_checked() {
    let (mut arena, _) = fixture();
    let empty = arena.allocate(&[], Capacity::default()).expect("empty");
    assert!(empty.sets.is_empty());
    assert_eq!(arena.counts.allocations, 0);
    assert!(arena.allocate(&layouts(1), need(2, 1)).is_err());
    let exact = arena
        .allocate(&layouts(256), need(256, 8192))
        .expect("exact");
    let next = arena
        .allocate(&layouts(1), need(1, 1))
        .expect("another block");
    let large = arena
        .allocate(&layouts(257), need(257, 8193))
        .expect("dedicated");
    assert_eq!(arena.counts.created, 3);
    drop((exact, next, large));
    assert!(arena.reset().is_err(), "recording has not been discarded");
    arena.discarded().expect("discarded");
    arena.reset().expect("reset");
    assert_eq!(arena.blocks.len(), 2);
    assert_eq!(arena.counts.destroyed, 1, "oversize not retained");
    let mut full = need(1, u32::MAX);
    assert!(full.add(vk::DescriptorType::SAMPLER, 1).is_err());
    assert!(full.add(vk::DescriptorType::STORAGE_IMAGE, 1).is_err());
    assert!(Capacity::new(usize::MAX).is_err());
}

#[test]
fn descriptor_exhaustion_retries_once_fresh_and_retention_is_bounded() {
    for exhaustion in [
        vk::Result::ERROR_OUT_OF_POOL_MEMORY,
        vk::Result::ERROR_FRAGMENTED_POOL,
    ] {
        let (mut arena, device) = fixture();
        device.0.lock().expect("state").errors.push_back(exhaustion);
        let first = arena.allocate(&layouts(2), need(2, 64)).expect("one retry");
        assert_eq!((arena.counts.created, arena.counts.allocations), (2, 2));
        let second = arena
            .allocate(&layouts(256), need(256, 8192))
            .expect("third block");
        drop((first, second));
        arena.discarded().expect("discard");
        arena.reset().expect("reset");
        assert_eq!(arena.blocks.len(), 2);
        assert_eq!(arena.counts.destroyed, 1);
    }
    let (mut arena, device) = fixture();
    device
        .0
        .lock()
        .expect("state")
        .errors
        .extend([vk::Result::ERROR_OUT_OF_POOL_MEMORY; 3]);
    assert!(arena.allocate(&layouts(2), need(2, 1)).is_err());
    assert_eq!(arena.counts.allocations, 2, "no third attempt");
}

#[test]
fn descriptor_allocation_failure_keeps_prior_draw_and_reset_failure_poisons() {
    let (mut arena, device) = fixture();
    let live = arena.allocate(&layouts(1), need(1, 1)).expect("first");
    device
        .0
        .lock()
        .expect("state")
        .errors
        .push_back(vk::Result::ERROR_OUT_OF_HOST_MEMORY);
    assert!(arena.allocate(&layouts(1), need(1, 1)).is_err());
    assert_eq!(arena.counts.allocations, 2, "non-pool error is not retried");
    arena.discarded().expect("discard");
    assert!(arena.reset().is_err(), "prior draw still owns its pool");
    drop(live);
    device.0.lock().expect("state").reset_error = Some(vk::Result::ERROR_OUT_OF_HOST_MEMORY);
    assert!(arena.reset().is_err());
    assert!(arena.allocate(&layouts(1), need(1, 1)).is_err(), "poisoned");
    drop(arena);
    assert!(device.0.lock().expect("state").pools.is_empty());
}

#[test]
fn descriptor_pool_creation_failure_leaves_no_pool_to_destroy() {
    let (mut arena, device) = fixture();
    device.0.lock().expect("state").create_error = Some(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY);
    assert!(arena.allocate(&layouts(1), need(1, 1)).is_err());
    drop(arena);
    let state = device.0.lock().expect("state");
    assert_eq!(
        (state.created, state.destroyed, state.allocations),
        (0, 0, 0)
    );
}

#[test]
fn descriptor_each_kind_exhausts_independently_of_sets_and_other_kinds() {
    for kind in super::super::descriptor_capacity::KINDS {
        let (mut arena, _) = fixture();
        let mut full_kind = Capacity::new(1).expect("one set");
        full_kind.add(kind, 8192).expect("full kind");
        let first = arena.allocate(&layouts(1), full_kind).expect("first");
        let empty = arena
            .allocate(&layouts(1), Capacity::new(1).expect("set"))
            .expect("empty set");
        assert_eq!(
            arena.counts.created, 1,
            "sets still fit, no descriptor demand"
        );
        let mut one = Capacity::new(1).expect("one set");
        one.add(kind, 1).expect("one descriptor");
        let second = arena
            .allocate(&layouts(1), one)
            .expect("new block for exhausted kind");
        assert_eq!(arena.counts.created, 2);
        assert_eq!(arena.counts.allocations, 3);
        drop((first, empty, second));
        arena.discarded().expect("discarded");
        arena.reset().expect("reset");
    }
}
