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
        request.depth = Some(DepthSpec::new(TargetSpec {
            address: OTHER,
            width: SIDE,
            height: SIDE,
            format: vk::Format::D32_SFLOAT,
            levels: 1,
            level: 0,
            layers: 1,
            layer: 0,
        }));
        request.depth_test.write = true;
    }
    request
}

/// Two draws into one colour target: the first waits for what came before; the second
/// continues its render pass (`pass.rs`), in raster order after it, with no barrier.
#[test]
fn a_colour_target_drawn_twice_in_one_batch() {
    let Some(mut device) = device() else { return };
    let first = barriers(&mut device, &into(RED, false), AT);
    assert!(first.iter().any(|it| it.layouts[1] == COLOR), "{first:?}");
    let second = barriers(&mut device, &into(GREEN, false), AT);
    assert_eq!(second, [], "a second colour draw in the same pass");
    device.finish(Flush::Wait).expect("finished");
}

/// Two draws into one depth target: the second continues the first's pass, with no barrier.
#[test]
fn a_depth_target_drawn_twice_in_one_batch() {
    let Some(mut device) = device() else { return };
    barriers(&mut device, &into(RED, true), OTHER);
    let second = barriers(&mut device, &into(GREEN, true), OTHER);
    assert_eq!(second, [], "a second depth draw in the same pass");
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

/// Only a depth target the draw neither writes nor clears may also be sampled by it.
#[test]
fn only_an_unwritten_depth_target_is_read_only() {
    let mut request = into(RED, true);
    let written = |request: &DrawRequest| request.written_targets().collect::<Vec<_>>();
    assert_eq!(written(&request), [AT, OTHER]);
    request.depth_test.write = false;
    assert_eq!(request.read_only_depth(), Some(OTHER));
    assert_eq!(written(&request), [AT]);
    if let Some(depth) = &mut request.depth {
        depth.clear = Some(1.0);
    }
    assert_eq!(request.read_only_depth(), None);
}

/// A depth target is unchanged by a draw that only tests against it: no depth write or
/// clear, no stencil test or clear.
#[test]
fn only_a_tested_depth_target_is_unchanged() {
    let mut request = into(RED, true);
    assert_eq!(request.unchanged_depth(), None, "it writes depth");
    request.depth_test.write = false;
    assert_eq!(request.unchanged_depth(), Some(OTHER));
    request.depth_test.stencil = true;
    assert_eq!(request.unchanged_depth(), None, "a stencil test may write");
    request.depth_test.stencil = false;
    request.stencil = Some(Default::default());
    assert_eq!(request.unchanged_depth(), None, "stencil state");
    request.stencil = None;
    if let Some(depth) = &mut request.depth {
        depth.stencil_clear = Some(0);
    }
    assert_eq!(request.unchanged_depth(), None, "a stencil clear");
}

/// A colour target is unchanged by a draw whose exports into it are all masked off, with no
/// start value to fill it with.
#[test]
fn only_a_masked_off_colour_target_is_unchanged() {
    let mut request = into(RED, false);
    assert_eq!(
        request.unchanged_colors(),
        Vec::<u64>::new(),
        "it writes red"
    );
    request.color_mut().blend.write_mask = 0;
    assert_eq!(request.unchanged_colors(), vec![AT]);
    request.color_mut().start = Some(GREEN);
    assert_eq!(
        request.unchanged_colors(),
        Vec::<u64>::new(),
        "a start value fills it"
    );
}

/// Two draws that sample the depth they only test against (First Light's sea, DEV5-FL):
/// where the device copies the plane for the first, the second uses that copy and continues
/// its render pass; a depth write between them ends both.
#[test]
fn draws_that_only_test_the_depth_they_sample_share_its_copy() {
    let Some(mut device) = device() else { return };
    device.record(&into(RED, true)).expect("depth drawn");
    let mut own = reading(SIDE);
    own.depth = into(RED, true).depth;
    own.depth_test.write = false;
    device.record(&own).expect("the first");
    let copies = |device: &RenderDevice| {
        let draws = device.batch.draws.iter();
        let made: usize = draws.clone().map(|it| it.parts.len()).sum();
        (made, draws.map(|it| it.shared_parts.len()).sum::<usize>())
    };
    if copies(&device).0 == 0 {
        // A device that samples the attached depth itself makes no copy to share.
        return device.finish(Flush::Wait).expect("finished");
    }
    // The second continues the first's pass (`pass.rs`): nothing is recorded for its depth.
    assert_eq!(barriers(&mut device, &own, OTHER), [], "the second");
    assert_eq!(copies(&device), (1, 1), "one copy, used again");
    device.record(&into(RED, true)).expect("depth drawn again");
    let third = barriers(&mut device, &own, OTHER);
    assert!(!third.is_empty(), "the third copies the plane first");
    assert_eq!(copies(&device), (2, 1), "a new copy after the write");
    device.finish(Flush::Wait).expect("finished");
}

/// A draw that samples its own depth target is refused while it writes depth; without the
/// write the target waits for the earlier depth draw and is attached and sampled read-only.
#[test]
fn a_draw_samples_its_own_depth_only_read_only() {
    let Some(mut device) = device() else { return };
    barriers(&mut device, &into(RED, true), OTHER);
    let mut own = reading(SIDE);
    own.depth = into(RED, true).depth;
    own.depth_test.write = true;
    let error = device.record(&own).expect_err("refused").to_string();
    assert!(error.contains("samples its own target"), "{error}");
    own.depth_test.write = false;
    let read = barriers(&mut device, &own, OTHER);
    let read_only = vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL;
    ordered(&read, [DEPTH, read_only], "sampling its own depth");
    ordered(&read, [read_only, read_only], "attaching it read-only");
    device.finish(Flush::Wait).expect("finished");
}
