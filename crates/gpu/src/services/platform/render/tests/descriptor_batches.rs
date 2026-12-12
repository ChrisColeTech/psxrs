#![allow(clippy::expect_used)]
//! Opt-in device verification only; no device is created without PSXRS_VULKAN.
use super::requests::{AT, RED, SIDE, device, draw};
use crate::services::flushes::Flush;
use crate::services::renderer::request::Bound;
use ash::vk::Handle;
use std::collections::HashSet;

#[test]
fn descriptor_device_128_draws_reuse_pools_and_keep_unique_stage_sets() {
    let Some(mut device) = device() else { return };
    println!("descriptor device: {:?}", device.context.place);
    let mut request = draw((AT, SIDE), RED, SIDE);
    request.vertex.bound.push((0, Bound::Words(vec![0; 16])));
    for round in 0..3 {
        let before = device.held.descriptors.counts;
        // Add without the automatic fullness flush so the entire batch can be inspected.
        for _ in 0..128 {
            device.add(&request, None).expect("recorded");
        }
        let sets: HashSet<_> = device
            .batch
            .draws
            .iter()
            .flat_map(|draw| draw.sets.iter().map(|set| set.as_raw()))
            .collect();
        // The pixel set is pushed, not allocated, where the device pushes (`push_sets.rs`).
        let pushed = device.batch.draws[0].pipeline.pushed.is_some();
        assert_eq!(
            sets.len(),
            128 * (2 - usize::from(pushed)),
            "the allocated stage sets remain unique while recorded"
        );
        assert!(
            device.held.descriptors.reset().is_err(),
            "recorded references forbid reset"
        );
        device.finish(Flush::Full).expect("completed");
        let after = device.held.descriptors.counts;
        println!("descriptor batch {round}: {before:?} -> {after:?}");
        assert_eq!(
            after.allocations - before.allocations,
            128,
            "one Vulkan allocation per draw"
        );
        assert_eq!(after.created - before.created, u64::from(round == 0));
        assert_eq!(after.destroyed - before.destroyed, 0);
        assert!(device.batch.draws.is_empty());
        let bytes = device
            .read_target(AT, SIDE, SIDE)
            .expect("read")
            .expect("target");
        assert!(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| *pixel == [255, 0, 0, 255])
        );
    }
}

#[test]
fn descriptor_device_refusal_without_recording_is_retired_by_empty_finish() {
    let Some(mut device) = device() else { return };
    println!("descriptor device: {:?}", device.context.place);
    let mut request = draw((AT, SIDE), RED, SIDE);
    let texture = crate::model::descriptors::Texture::from_words([0, 0, 0, 0xfac, 0, 0, 0, 0]);
    request
        .vertex
        .bound
        .push((0, Bound::Target(AT + 1, texture)));
    assert!(
        device.record(&request).is_err(),
        "target binding fails after sets allocated"
    );
    assert!(device.batch.draws.is_empty());
    let created = device.held.descriptors.counts.created;
    device
        .finish(Flush::Wait)
        .expect("discard empty recording and reset");
    let request = draw((AT, SIDE), RED, SIDE);
    assert!(device.draw_counting(&request).expect("counted").is_some());
    assert_eq!(
        device.held.descriptors.counts.created, created,
        "reused after refusal"
    );
    device.record(&request).expect("unsubmitted draw");
    drop(device); // RenderDevice discards the recording before any descriptor owner drops.
}
