#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): images for parts of targets, kept from batch to batch, on
//! physical device 1. Run these with the validation layer too.

use ash::vk;

use super::super::RenderDevice;
use super::super::requests::{RED, SIDE, device, draw};
use crate::model::descriptors::Texture;
use crate::services::flushes::Flush;
use crate::services::platform::resources::{HostBuffer, layers, transition};
use crate::services::renderer::request::{Bound, DrawRequest};

/// The target whose parts are sampled.
const SOURCE: u64 = 0x2_0000;
/// Where the sampling draws draw.
const INTO: u64 = 0x4_0000;
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const HALF: u32 = SIDE / 2;

/// A draw that samples the top-left `side` x `side` texels of `SOURCE`.
fn sampling(side: u32) -> DrawRequest {
    let size = (side - 1) | (side - 1) << 14;
    let texture = Texture::from_words([0, 0, size, 0xfac, 0, 0, 0, 0]);
    let mut request = draw((INTO, SIDE), RED, SIDE);
    request
        .vertex
        .bound
        .push((0, Bound::Target(SOURCE, texture)));
    request
}

/// The part images held by the open batch's draws, in order.
fn held(device: &RenderDevice) -> Vec<vk::Image> {
    let draws = device.batch.draws.iter();
    draws
        .flat_map(|it| it.parts.iter().map(|part| part.image.image))
        .collect()
}

fn free(device: &RenderDevice) -> Vec<vk::Image> {
    let parts = device.held.parts.free.iter();
    parts.map(|(_, image)| image.image).collect()
}

/// The texels of the free part image, read back through a device copy.
fn texels(device: &mut RenderDevice, image: vk::Image) -> Vec<u8> {
    let color = vk::ImageAspectFlags::COLOR;
    let bytes = u64::from(HALF * HALF * 4);
    let staging = HostBuffer::read_back(&device.context, bytes).expect("staging");
    let context = device.context.clone();
    let (sampled, reading) = (
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
    );
    let commands = &mut device.commands;
    let run = commands.run(None, None, |buffer| {
        let gpu = &context.device;
        transition(gpu, buffer, image, color, sampled, reading);
        let extent = vk::Extent2D {
            width: HALF,
            height: HALF,
        };
        let region = [vk::BufferImageCopy::default()
            .image_subresource(layers(color))
            .image_extent(extent.into())];
        // SAFETY: the image is idle and in the transfer layout; the region is all of it, and
        // the buffer holds it.
        unsafe { gpu.cmd_copy_image_to_buffer(buffer, image, reading, staging.buffer, &region) };
        transition(gpu, buffer, image, color, reading, sampled);
        Ok(())
    });
    run.expect("read back");
    staging.bytes()[..bytes as usize].to_vec()
}

fn all(texels: &[u8], color: [f32; 4]) -> bool {
    let wanted = color.map(|value| value as u8 * 255);
    texels
        .as_chunks::<4>()
        .0
        .iter()
        .all(|texel| *texel == wanted)
}

/// A finished batch's part images are kept, and a later batch's part of the same size takes
/// one, which its copy fills again: the second batch's image shows the new colour. Two draws
/// of one batch that sample the same part with no draw into its target between them share one
/// copy (S7d-1); another size gets one of its own.
#[test]
fn part_images_are_used_again_after_their_batch() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("red");
    device.record(&sampling(HALF)).expect("sampled");
    device.record(&sampling(HALF)).expect("sampled again");
    let first = held(&device);
    assert_eq!(first.len(), 1, "one copy for both draws");
    let shared = &device.batch.draws[2].shared_parts;
    assert_eq!(shared.iter().map(|it| it.image).collect::<Vec<_>>(), first);
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(free(&device), first, "kept once its last holder let it go");
    assert!(all(&texels(&mut device, first[0]), RED));

    device
        .record(&draw((SOURCE, SIDE), GREEN, SIDE))
        .expect("green");
    device.record(&sampling(HALF)).expect("sampled");
    device.record(&sampling(HALF / 2)).expect("a smaller part");
    let second = held(&device);
    assert_eq!(second[0], first[0], "a kept image");
    assert!(!first.contains(&second[1]), "another size");
    assert!(free(&device).is_empty(), "taken while its draw holds it");
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(free(&device).len(), 2);
    assert!(all(&texels(&mut device, second[0]), GREEN), "filled again");
}

/// A draw into the target between two samplings ends the sharing: the second draw gets its
/// own copy, which shows what was drawn in between, and the first copy keeps the old texels.
#[test]
fn a_draw_into_the_target_between_gives_a_new_copy() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("red");
    device.record(&sampling(HALF)).expect("sampled");
    device
        .record(&draw((SOURCE, SIDE), GREEN, SIDE))
        .expect("green");
    device.record(&sampling(HALF)).expect("sampled after");
    let images = held(&device);
    assert_eq!(images.len(), 2, "a copy for each side of the write");
    assert!(
        device
            .batch
            .draws
            .iter()
            .all(|it| it.shared_parts.is_empty())
    );
    device.finish(Flush::Wait).expect("finished");
    assert!(
        all(&texels(&mut device, images[0]), RED),
        "before the write"
    );
    assert!(
        all(&texels(&mut device, images[1]), GREEN),
        "after the write"
    );
}

/// GTA VI's read of a UNORM target through an SRGB T# (data format 10, number type 9): the
/// part is an SRGB image holding the target's bits unchanged (the view decodes them), and the
/// whole target is viewed as SRGB through its format list. Run with the validation layer: a
/// view outside the list or a usage the view's format lacks is a validation error.
#[test]
fn a_unorm_target_is_sampled_through_an_srgb_view() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("red");
    let srgb = |side: u32| {
        let mut request = sampling(side);
        let size = (side - 1) | (side - 1) << 14;
        let texture = Texture::from_words([0, 10 << 20 | 9 << 26, size, 0xfac, 0, 0, 0, 0]);
        request.vertex.bound[0] = (0, Bound::Target(SOURCE, texture));
        request
    };
    device.record(&srgb(HALF)).expect("a part as SRGB");
    device
        .record(&srgb(SIDE))
        .expect("the whole target as SRGB");
    let part = &device.batch.draws[1].parts[0];
    assert_eq!(part.format, vk::Format::R8G8B8A8_SRGB);
    let image = part.image.image;
    device.finish(Flush::Wait).expect("finished");
    assert!(all(&texels(&mut device, image), RED), "the bits, unchanged");
}

/// GTA VI's one-channel target in the reversed alternate order: an alpha-only image, drawn
/// into, then sampled through a one-channel T# (data format 1), its part copied in the same
/// format. Run with the validation layer: the attachment and the views must be valid.
#[test]
fn an_alpha_only_target_is_drawn_and_sampled() {
    let Some(mut device) = device() else { return };
    assert!(
        device.context.supported.alpha_targets,
        "maintenance5 on this card"
    );
    let mut half = draw((SOURCE, SIDE), [0.0, 0.0, 0.0, 0.5], SIDE);
    let alpha = vk::Format::A8_UNORM_KHR;
    half.color.as_mut().expect("a target").format = alpha;
    device.record(&half).expect("drawn");
    let mut request = sampling(HALF);
    let size = (HALF - 1) | (HALF - 1) << 14;
    let texture = Texture::from_words([0, 1 << 20, size, 0xfac, 0, 0, 0, 0]);
    request.vertex.bound[0] = (0, Bound::Target(SOURCE, texture));
    device.record(&request).expect("sampled");
    assert_eq!(device.batch.draws[1].parts[0].format, alpha);
    device.finish(Flush::Wait).expect("finished");
}

/// Past the limit, a finished batch's part images are freed, not kept.
#[test]
fn part_images_past_the_limit_are_freed() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("red");
    device.record(&sampling(HALF)).expect("sampled");
    device.record(&sampling(HALF / 2)).expect("another size");
    let one = device.batch.draws[1].parts[0].image.bytes;
    device.held.parts.limit = one;
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(free(&device).len(), 1, "one fits");
    assert!(device.held.parts.bytes <= device.held.parts.limit);
}
