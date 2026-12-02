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
    parts.map(|part| part.image.image).collect()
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
/// one, which its copy fills again: the second batch's image shows the new colour. Two parts
/// in one batch never share an image, and another size gets one of its own.
#[test]
fn part_images_are_used_again_after_their_batch() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("red");
    device.record(&sampling(HALF)).expect("sampled");
    device.record(&sampling(HALF)).expect("sampled again");
    let first = held(&device);
    assert_eq!(first.len(), 2);
    assert_ne!(first[0], first[1], "one image for each draw in a batch");
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(free(&device), first, "both kept");
    assert!(all(&texels(&mut device, first[0]), RED));

    device
        .record(&draw((SOURCE, SIDE), GREEN, SIDE))
        .expect("green");
    device.record(&sampling(HALF)).expect("sampled");
    device.record(&sampling(HALF / 2)).expect("a smaller part");
    let second = held(&device);
    assert!(first.contains(&second[0]), "a kept image");
    assert!(!first.contains(&second[1]), "another size");
    assert_eq!(free(&device).len(), 1, "taken while its draw holds it");
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(free(&device).len(), 3);
    assert!(all(&texels(&mut device, second[0]), GREEN), "filled again");
}

/// Past the limit, a finished batch's part images are freed, not kept.
#[test]
fn part_images_past_the_limit_are_freed() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((SOURCE, SIDE), RED, SIDE))
        .expect("red");
    device.record(&sampling(HALF)).expect("sampled");
    device.record(&sampling(HALF)).expect("sampled again");
    let one = device.batch.draws[1].parts[0].image.bytes;
    device.held.parts.limit = one;
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(free(&device).len(), 1, "one fits");
    assert!(device.held.parts.bytes <= device.held.parts.limit);
}
