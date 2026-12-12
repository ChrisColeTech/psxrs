//! Fresh independent sampler/view creation, with the existing pipeline/record/retirement path.
use super::super::{
    DrawObjects, RenderDevice, record,
    requests::{RED, device, draw},
    retirement::Retained,
};
use super::{
    reference::{Counts, OneShot},
    scene::{GREEN, INTO, SMALL, SOURCE, small_sampling},
};
use crate::services::{
    flushes::Flush,
    renderer::request::{Bound, DrawRequest},
};
use ash::vk;
use std::{collections::HashSet, rc::Rc, sync::Arc};

fn one_shot_record(
    device: &mut RenderDevice,
    request: &DrawRequest,
    swapped: bool,
    counts: &Rc<Counts>,
) -> Retained<OneShot> {
    device
        .ensure(request.color_target().expect("color"), false)
        .expect("output");
    let (mut objects, load) = DrawObjects::build(
        &device.context,
        request,
        &device.targets,
        &mut device.held,
        &[],
    )
    .expect("ordinary pipeline/sets");
    record::check(request, &objects, &device.targets).expect("valid draw");
    assert_eq!((objects.views.len(), objects.samplers.len()), (1, 1));
    let stage = request.pixel.as_ref().expect("pixel");
    let Bound::Sampler(spec) = &stage.bound[1].1 else {
        panic!("sampler")
    };
    let owned = Retained::new(
        OneShot::create(
            &device.context,
            device.targets[&SOURCE].image.image,
            objects.views[0].clone(),
            spec,
            swapped,
            counts,
        ),
        &device.retention,
    );
    // Creation counts, not numeric handle inequality, prove fresh creation: Vulkan may
    // internally deduplicate identical samplers and return the same reference-counted handle.
    // Replace only this NEW, never-recorded set's two infos. Reference values do not come
    // from SamplerKey/ViewKey; reuse only layouts, SPIR-V and ordinary draw/retirement code.
    for (binding, bound) in &stage.bound {
        let (kind, info) = match bound {
            Bound::Target(..) => (
                vk::DescriptorType::SAMPLED_IMAGE,
                vk::DescriptorImageInfo::default()
                    .image_view(owned.view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            ),
            Bound::Sampler(_) => (
                vk::DescriptorType::SAMPLER,
                vk::DescriptorImageInfo::default().sampler(owned.sampler),
            ),
            _ => panic!("fixture has exactly an image and sampler"),
        };
        // A pushed pixel set (`push_sets.rs`) takes the write after its own: the later wins.
        if let Some(pushed) = &mut objects.pushed {
            pushed.image(*binding, kind, info);
            continue;
        }
        let infos = [info];
        let writes = [vk::WriteDescriptorSet::default()
            .dst_set(objects.sets[1])
            .dst_binding(*binding)
            .descriptor_type(kind)
            .image_info(&infos)];
        // SAFETY: fresh set, stable infos, fresh reference owners held through completion below.
        unsafe { device.context.device.update_descriptor_sets(&writes, &[]) };
    }
    let buffer = device
        .batch
        .record(&mut device.commands)
        .expect("recording");
    let result = record::draw(
        &device.context.device,
        buffer,
        request,
        &objects,
        &mut device.targets,
        &mut device.batch.pass,
    );
    device.batch.hold(objects, load);
    result.expect("recorded");
    owned
}

fn analytic_pixels(pixels: &[u8], swapped: bool, linear: bool) {
    assert_eq!(pixels.len(), (SMALL * SMALL * 4) as usize);
    for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let x = (index as u32 % SMALL) as f32;
        let red = if linear {
            (((x + 0.5) * 2.0 / SMALL as f32 - 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
        } else if x < (SMALL / 2) as f32 {
            0
        } else {
            255
        };
        let expected = if swapped {
            [0, 255 - red, red, 255]
        } else {
            [red, 255 - red, 0, 255]
        };
        for (found, want) in pixel.iter().zip(expected) {
            assert!(
                found.abs_diff(want) <= u8::from(linear),
                "{pixel:?} != {expected:?}"
            );
        }
    }
}

#[test]
fn objects_device_cached_matches_independent_one_shot_sampling() {
    let Some(mut cached) = device() else { return };
    let mut reference = RenderDevice::create(&cached.context).expect("reference renderer");
    println!("objects comparison device: {:?}", cached.context.place);
    reference.held.samplers.test_limit(0);
    for device in [&mut cached, &mut reference] {
        device.draw(&draw((SOURCE, 2), RED, 2)).expect("red");
        device
            .draw(&draw((SOURCE, 2), GREEN, 1))
            .expect("green left column");
    }
    reference
        .targets
        .get_mut(&SOURCE)
        .expect("source")
        .image
        .test_view_limit(0);
    let cached_parent = cached.targets[&SOURCE].image.test_allocation_owners();
    let reference_parent = reference.targets[&SOURCE].image.test_allocation_owners();
    let variants: Vec<_> = [false, true]
        .into_iter()
        .flat_map(|swapped| {
            [false, true]
                .into_iter()
                .map(move |linear| (swapped, linear, small_sampling(INTO, swapped, linear)))
        })
        .collect();
    let counts = Rc::new(Counts::default());
    let mut distinct = HashSet::new();
    let mut uses = 0;
    let mut cached_views = Vec::new();
    let mut cached_samplers = Vec::new();
    for _ in 0..8 {
        for (swapped, linear, request) in &variants {
            cached.record(request).expect("cached record");
            let draw = cached.batch.draws.last().expect("queued");
            cached_views.push(Arc::downgrade(&draw.views[0]));
            cached_samplers.push(Arc::downgrade(&draw.samplers[0]));
            let owned = one_shot_record(&mut reference, request, *swapped, &counts);
            for device in [&cached, &reference] {
                assert_eq!(
                    device.targets[&SOURCE].image.layout,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                );
            }
            assert!(
                reference_parent() > 2,
                "fresh parent lease held while queued"
            );
            reference.finish(Flush::Wait).expect("reference completed");
            let expected = reference
                .read_target(INTO, SMALL, SMALL)
                .expect("read")
                .expect("target");
            let actual = cached
                .read_target(INTO, SMALL, SMALL)
                .expect("read")
                .expect("target");
            assert_eq!(actual, expected, "cached versus independent fresh objects");
            analytic_pixels(&expected, *swapped, *linear);
            distinct.insert(expected);
            drop(owned);
            uses += 1;
            for index in 0..2 {
                assert_eq!(counts.created[index].get(), uses);
                assert_eq!(counts.destroyed[index].get(), uses, "normal one-shot drop");
            }
            assert_eq!(reference_parent(), 2, "controller and empty cache only");
        }
    }
    assert_eq!(
        distinct.len(),
        4,
        "filter and swizzle variants are pixel-distinct"
    );
    assert_eq!(cached.held.samplers.created, 2);
    assert_eq!(cached.targets[&SOURCE].image.view_creations(), 2);
    assert_eq!(reference.held.samplers.created, uses as u64);
    assert_eq!(
        reference.targets[&SOURCE].image.view_creations(),
        uses as u64
    );
    drop((cached, reference));
    assert_eq!((cached_parent(), reference_parent()), (0, 0));
    assert!(cached_views.iter().all(|weak| weak.strong_count() == 0));
    assert!(cached_samplers.iter().all(|weak| weak.strong_count() == 0));
    println!("comparison: {uses} byte-equal draws; fresh samplers/views created=dropped={uses}");
}
