#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): the barrier that batching must record before a draw uses a
//! target that an earlier draw in the same batch wrote, on physical device 1. Each case reads
//! what `barriers::barrier` was asked to record while the batch is still open, so nothing
//! depends on how the GPU overlaps the draws. Without these barriers the pictures still came
//! out right here, and the validation layer's synchronization checks reported nothing.

use ash::vk;

use super::RenderDevice;
use super::requests::{AT, RED, SIDE, device, draw};
use crate::model::descriptors::Texture;
use crate::services::flushes::Flush;
use crate::services::platform::resources::{RECORDED, Recorded};
use crate::services::renderer::request::{Bound, DepthSpec, DrawRequest, TargetSpec};

/// A second target, drawn into or sampled.
const OTHER: u64 = 0x2_0000;
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const COLOR: vk::ImageLayout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
const DEPTH: vk::ImageLayout = vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL;
const SAMPLED: vk::ImageLayout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;

/// Records the draw into the open batch, and answers the barriers that it recorded for the
/// target at `address`.
fn barriers(device: &mut RenderDevice, request: &DrawRequest, address: u64) -> Vec<Recorded> {
    RECORDED.with_borrow_mut(Vec::clear);
    device.record(request).expect("recorded");
    assert!(device.batch.is_open(), "nothing was submitted");
    let image = device.targets[&address].image.image;
    let mine = |all: &Vec<Recorded>| all.iter().filter(|it| it.image == image).copied().collect();
    RECORDED.with_borrow(mine)
}

/// One of them orders every earlier access to the image before every later one, with this
/// change of layout (which may be none).
fn ordered(found: &[Recorded], layouts: [vk::ImageLayout; 2], what: &str) {
    let all = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
    let wanted = Recorded {
        image: found.first().map_or(vk::Image::null(), |it| it.image),
        layouts,
        access: [all, all],
        stages: [vk::PipelineStageFlags::ALL_COMMANDS; 2],
    };
    assert!(found.contains(&wanted), "{what}: {found:?}");
}

/// A draw into a colour target, and optionally into a depth target at `OTHER`.
fn into(color: [f32; 4], depth: bool) -> DrawRequest {
    let mut request = draw((AT, SIDE), color, SIDE);
    if depth {
        request.depth = Some(DepthSpec {
            target: TargetSpec {
                address: OTHER,
                width: SIDE,
                height: SIDE,
                format: vk::Format::D32_SFLOAT,
            },
            clear: None,
            stencil_clear: None,
        });
        request.depth_test.write = true;
    }
    request
}

/// Two draws into one colour target: the second waits for the first, in the same layout.
#[test]
fn a_colour_target_drawn_twice_in_one_batch() {
    let Some(mut device) = device() else { return };
    barriers(&mut device, &into(RED, false), AT);
    let second = barriers(&mut device, &into(GREEN, false), AT);
    ordered(&second, [COLOR, COLOR], "a second colour draw");
    device.finish(Flush::Wait).expect("finished");
}

/// Two draws into one depth target: the second waits for the first, in the same layout.
#[test]
fn a_depth_target_drawn_twice_in_one_batch() {
    let Some(mut device) = device() else { return };
    barriers(&mut device, &into(RED, true), OTHER);
    let second = barriers(&mut device, &into(GREEN, true), OTHER);
    ordered(&second, [DEPTH, DEPTH], "a second depth draw");
    device.finish(Flush::Wait).expect("finished");
}

/// A draw that reads the target at `OTHER` through a texture `side` texels square.
fn reading(side: u32) -> DrawRequest {
    let size = (side - 1) | (side - 1) << 14;
    let texture = Texture::from_words([0, 0, size, 0xfac, 0, 0, 0, 0]);
    let mut request = into(GREEN, false);
    let other = Bound::Target(OTHER, texture);
    request.vertex.bound.push((0, other));
    request
}

/// A target drawn, then read by the next draw, then drawn into again: each use waits for the
/// one before it, with its change of layout. A texture over all of it samples it where it is,
/// and a smaller one copies its part first.
#[test]
fn a_target_read_after_a_draw_and_drawn_again() {
    let Some(mut device) = device() else { return };
    let into_other = |color| draw((OTHER, SIDE), color, SIDE);
    barriers(&mut device, &into_other(RED), OTHER);
    let sampled = barriers(&mut device, &reading(SIDE), OTHER);
    ordered(&sampled, [COLOR, SAMPLED], "sampling a drawn target");
    let again = barriers(&mut device, &into_other(GREEN), OTHER);
    ordered(&again, [SAMPLED, COLOR], "drawing into a sampled target");
    let copied = barriers(&mut device, &reading(1), OTHER);
    let copying = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
    ordered(&copied, [COLOR, SAMPLED], "reading part of a drawn target");
    ordered(&copied, [SAMPLED, copying], "copying a part");
    let again = barriers(&mut device, &into_other(RED), OTHER);
    ordered(&again, [copying, COLOR], "drawing into a copied target");
    device.finish(Flush::Wait).expect("finished");
}

/// A batch recorded while the one before it is still in flight: its first use of a target
/// that one drew into, or sampled, waits for it. The queue orders submissions, and these
/// barriers order the accesses.
#[test]
fn a_target_used_after_a_batch_in_flight() {
    let Some(mut device) = device() else { return };
    barriers(&mut device, &into(RED, true), AT);
    device.send(Flush::EndOfPipe).expect("sent");
    assert_eq!(device.flight.sent.len(), 1, "in flight");
    let colour = barriers(&mut device, &into(GREEN, true), AT);
    ordered(
        &colour,
        [COLOR, COLOR],
        "a colour target drawn after a sent batch",
    );
    let depth = device.targets[&OTHER].image.image;
    let recorded = RECORDED.with_borrow(Clone::clone);
    let depth: Vec<Recorded> = recorded
        .into_iter()
        .filter(|it| it.image == depth)
        .collect();
    ordered(
        &depth,
        [DEPTH, DEPTH],
        "a depth target drawn after a sent batch",
    );
    let mut sampling = draw((OTHER + 0x1000, SIDE), RED, SIDE);
    sampling
        .vertex
        .bound
        .push((0, Bound::Target(AT, sampled_whole())));
    device.send(Flush::EndOfPipe).expect("sent");
    let sampled = barriers(&mut device, &sampling, AT);
    ordered(
        &sampled,
        [COLOR, SAMPLED],
        "sampling a target drawn in a sent batch",
    );
    device.send(Flush::EndOfPipe).expect("sent");
    let again = barriers(&mut device, &into(RED, false), AT);
    ordered(
        &again,
        [SAMPLED, COLOR],
        "drawing into a target sampled in a sent batch",
    );
    device.finish(Flush::Wait).expect("finished");
}

/// A texture over all of a `SIDE`-square target.
fn sampled_whole() -> Texture {
    let side = SIDE - 1;
    Texture::from_words([0, 0, side | side << 14, 0xfac, 0, 0, 0, 0])
}
