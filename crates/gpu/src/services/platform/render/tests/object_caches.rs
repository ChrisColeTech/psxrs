#![allow(clippy::expect_used)]
//! Opt-in real Vulkan sampler/view reuse, pixel and P02 lifetime integration.
#[path = "object_compare.rs"]
mod compare;
#[path = "object_cycles.rs"]
mod cycles;
#[path = "object_reference.rs"]
mod reference;
#[path = "object_scene.rs"]
mod scene;
use super::requests::{RED, SIDE, device, draw};
use crate::services::flushes::Flush;
use ash::vk::Handle;
use scene::{GREEN, INTO, SOURCE, sampling};
use std::collections::HashSet;
use std::sync::Arc;

#[test]
fn object_scene_compiles_sampling_bindings_without_a_device() {
    for (swapped, linear) in [(false, false), (true, false), (false, true)] {
        let request = sampling(SIDE, swapped, linear);
        assert_eq!(request.pixel.expect("pixel").bound.len(), 2);
    }
}

#[test]
fn objects_device_1000_draws_reuse_handles_and_group_each_stage_update() {
    let Some(mut device) = device() else { return };
    println!("objects device: {:?}", device.context.place);
    device
        .draw(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("source");
    let request = sampling(SIDE, false, false);
    device.record(&request).expect("first");
    let objects = device.batch.draws.last().expect("recorded");
    let (sampler, view) = (objects.samplers[0].clone(), objects.views[0].clone());
    for _ in 1..1000 {
        device.record(&request).expect("reused");
        if let Some(objects) = device.batch.draws.last() {
            assert!(Arc::ptr_eq(&sampler, &objects.samplers[0]));
            assert!(Arc::ptr_eq(&view, &objects.views[0]));
        }
    }
    let sets: HashSet<_> = device
        .batch
        .draws
        .iter()
        .flat_map(|draw| draw.sets.iter())
        .map(|set| set.as_raw())
        .collect();
    // The pixel set is pushed, not allocated or updated, where the device pushes.
    let pushed = usize::from(device.batch.draws[0].pipeline.pushed.is_some());
    assert_eq!(sets.len(), device.batch.draws.len() * (2 - pushed));
    device.finish(Flush::Wait).expect("completed");
    assert_eq!(device.held.samplers.created, 1);
    assert_eq!(device.targets[&SOURCE].image.view_creations(), 1);
    assert_eq!(
        device.held.descriptor_updates,
        1000 * (1 - pushed as u64),
        "two bindings, one update/stage, none for a pushed one"
    );
    let pixels = device
        .read_target(INTO, SIDE, SIDE)
        .expect("read")
        .expect("target");
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [255, 0, 0, 255])
    );
    device
        .draw(&sampling(SIDE, true, false))
        .expect("swizzled view");
    let pixels = device
        .read_target(INTO, SIDE, SIDE)
        .expect("read")
        .expect("target");
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [0, 0, 255, 255])
    );
    assert_eq!(device.targets[&SOURCE].image.view_creations(), 2);
    // Replacing the target must use its new allocation, even while an old view lease survives.
    device
        .draw(&draw((SOURCE, 2), RED, 2))
        .expect("new allocation");
    device
        .draw(&draw((SOURCE, 2), GREEN, 1))
        .expect("left green");
    device.record(&sampling(2, false, false)).expect("nearest");
    let next = device.batch.draws.last().expect("draw").views[0].clone();
    assert_ne!(view.handle, next.handle);
    device.finish(Flush::Wait).expect("completed");
    let pixels = device
        .read_target(INTO, SIDE, SIDE)
        .expect("read")
        .expect("target");
    for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(
            *pixel,
            if i as u32 % SIDE < SIDE / 2 {
                [0, 255, 0, 255]
            } else {
                [255, 0, 0, 255]
            }
        );
    }
    device
        .draw(&sampling(2, false, true))
        .expect("linear sampler");
    let pixels = device
        .read_target(INTO, SIDE, SIDE)
        .expect("read")
        .expect("target");
    for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let x = (i as u32 % SIDE) as f32;
        let red = (((x + 0.5) * 2.0 / SIDE as f32 - 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
        assert!(pixel[0].abs_diff(red) <= 1 && pixel[1].abs_diff(255 - red) <= 1);
        assert_eq!([pixel[2], pixel[3]], [0, 255]);
    }
    assert_eq!(device.held.samplers.created, 2);
    drop((sampler, view, next));
}

#[test]
fn objects_device_part_view_reused_but_pixels_are_copied_again() {
    let Some(mut device) = device() else { return };
    println!("objects device: {:?}", device.context.place);
    let request = sampling(SIDE / 2, false, false);
    device
        .draw(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("red source");
    device.record(&request).expect("red part");
    let first = device.batch.draws.last().expect("draw").views[0].clone();
    let pixels = device
        .read_target(INTO, SIDE, SIDE)
        .expect("read")
        .expect("target");
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [255, 0, 0, 255])
    );
    device
        .draw(&draw((SOURCE, SIDE), GREEN, SIDE))
        .expect("new contents");
    device.record(&request).expect("green part");
    let last = device.batch.draws.last().expect("draw");
    assert!(
        Arc::ptr_eq(&first, &last.views[0]),
        "same allocation's immutable view"
    );
    assert_eq!(last.parts[0].image.view_creations(), 1);
    let pixels = device
        .read_target(INTO, SIDE, SIDE)
        .expect("read")
        .expect("target");
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 255, 0, 255])
    );
}
