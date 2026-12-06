//! 1,000 bounded replacement/eviction cycles with old allocations still leased by queued draws.
use super::super::requests::{RED, device, draw};
use super::scene::{GREEN, INTO, SMALL, SOURCE, small_sampling};
use crate::services::flushes::Flush;
use ash::vk;
use std::sync::Arc;

#[test]
fn objects_device_1000_replacement_eviction_pixel_cycles() {
    let Some(mut device) = device() else { return };
    println!("objects cycles device: {:?}", device.context.place);
    device.held.samplers.test_limit(1);
    let addresses = [INTO, INTO + 0x1000, INTO + 0x2000, INTO + 0x3000];
    let requests = [
        small_sampling(addresses[0], false, false),
        small_sampling(addresses[1], true, true),
        small_sampling(addresses[2], false, false),
        small_sampling(addresses[3], false, false),
    ];
    for request in &requests {
        device
            .ensure(request.color_target().expect("color"), false)
            .expect("small output");
    }
    let paints = [draw((SOURCE, 2), RED, 2), draw((SOURCE, 2), GREEN, 2)];
    let mut released = [0usize; 3]; // samplers, sampled views, image/memory allocations
    for cycle in 0..1000 {
        let old_color = cycle % 2;
        let new_color = 1 - old_color;
        let ended = device.batch.ended.len();
        let created = device.held.samplers.created;
        device.record(&paints[old_color]).expect("old source draw");
        let image = &mut device.targets.get_mut(&SOURCE).expect("source").image;
        image.test_view_limit(1);
        let old_image = image.image;
        let old_parent = image.test_allocation_owners();
        let mut views = Vec::new();
        let mut samplers = Vec::new();
        for request in &requests[..3] {
            device.record(request).expect("queued old sample");
            let objects = device.batch.draws.last().expect("still queued");
            views.push(objects.views[0].clone());
            samplers.push(objects.samplers[0].clone());
            assert_eq!(
                device.targets[&SOURCE].image.layout,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
            );
        }
        // A -> B -> A in capacity one must create three distinct live owners, even though
        // the first and third full keys match. The intervening view swaps R/B; sampler filters.
        assert!(!Arc::ptr_eq(&views[0], &views[1]));
        assert!(!Arc::ptr_eq(&views[0], &views[2]));
        assert!(!Arc::ptr_eq(&samplers[0], &samplers[1]));
        assert!(!Arc::ptr_eq(&samplers[0], &samplers[2]));
        assert_eq!(device.targets[&SOURCE].image.view_creations(), 3);
        // Test-only controller removal stresses ownership beyond production ensure's flush.
        // It does not bypass a device wait on submitted work: these commands are still queued.
        drop(device.targets.remove(&SOURCE).expect("old controller"));
        assert_eq!(
            old_parent(),
            3,
            "only the three distinct view owners retain the allocation"
        );
        device
            .record(&paints[new_color])
            .expect("replacement source draw");
        let replacement = &device.targets[&SOURCE].image;
        assert_ne!(replacement.image, old_image, "old image is still live");
        let new_parent = replacement.test_allocation_owners();
        device.record(&requests[3]).expect("new allocation sample");
        let last = device.batch.draws.last().expect("queued replacement");
        assert!(Arc::ptr_eq(&samplers[2], &last.samplers[0]));
        assert!(views.iter().all(|old| old.handle != last.views[0].handle));
        views.push(last.views[0].clone());
        assert_eq!(device.targets[&SOURCE].image.view_creations(), 1);
        assert_eq!(
            device.targets[&SOURCE].image.layout,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        );
        drop(
            device
                .targets
                .remove(&SOURCE)
                .expect("replacement controller"),
        );
        assert_eq!((old_parent(), new_parent()), (3, 1));
        assert_eq!(
            device.batch.ended.len(),
            ended,
            "no submission hid early destruction"
        );
        assert_eq!(
            device.batch.draws.len(),
            6,
            "both generations remain queued"
        );
        assert_eq!(device.held.samplers.created - created, 3);
        let view_probes: Vec<_> = views.iter().map(Arc::downgrade).collect();
        let sampler_probes: Vec<_> = samplers.iter().map(Arc::downgrade).collect();
        // Drop test leases BEFORE submission: only DrawObjects may now protect these views
        // and their removed parent allocations. Weak probes cannot accidentally save a bug.
        drop((views, samplers));
        assert_eq!((old_parent(), new_parent()), (3, 1));
        assert!(view_probes.iter().all(|weak| weak.strong_count() == 1));
        device
            .finish(Flush::Wait)
            .expect("both generations completed");
        assert_eq!(
            (old_parent(), new_parent()),
            (0, 0),
            "normal parent destruction"
        );
        assert!(view_probes.iter().all(|weak| weak.strong_count() == 0));
        device.held.samplers.test_limit(1); // Release the one cache-owned sampler after completion.
        assert!(sampler_probes.iter().all(|weak| weak.strong_count() == 0));
        for (index, address) in addresses.iter().enumerate() {
            let color = if index == 3 { new_color } else { old_color };
            let pixel = match (color, index == 1) {
                (0, false) => [255, 0, 0, 255],
                (0, true) => [0, 0, 255, 255],
                _ => [0, 255, 0, 255],
            };
            let pixels = device
                .read_target(*address, SMALL, SMALL)
                .expect("read")
                .expect("output");
            assert_eq!(pixels.len(), (SMALL * SMALL * 4) as usize);
            assert!(
                pixels.as_chunks::<4>().0.iter().all(|p| *p == pixel),
                "cycle {cycle}, output {index}: stale/replaced/evicted sample"
            );
        }
        for (count, amount) in released.iter_mut().zip([3, 4, 2]) {
            *count += amount;
        }
    }
    assert_eq!(released, [3000, 4000, 2000]);
    assert_eq!(device.held.samplers.created, 3000);
    let output_parents: Vec<_> = device
        .targets
        .values()
        .map(|target| target.image.test_allocation_owners())
        .collect();
    assert_eq!(output_parents.len(), 4);
    drop(device);
    assert!(output_parents.iter().all(|owners| owners() == 0));
    println!(
        "1000 cycles: created/released owners samplers=3000 views=4000 parents=2000; outputs=4"
    );
}
