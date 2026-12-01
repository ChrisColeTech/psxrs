#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): two draws that differ only in their viewport's depth range, on
//! physical device 1. A PS4 viewport is held to 0 to 1; a PS5 one may be -1 to 1
//! (`VK_EXT_depth_range_unrestricted`).

use ash::vk;

use super::RenderDevice;
use super::requests::{AT, RED, SIDE, cover, device, draw};
use crate::services::renderer::request::{DepthSpec, TargetSpec};

/// Draws red at z/w = 0.5 where its depth is less than 0.25, and answers whether every pixel
/// was drawn (or none was).
fn drawn(device: &mut RenderDevice, color: u64, [least, greatest]: [f32; 2]) -> bool {
    let mut request = draw((color, SIDE), RED, SIDE);
    request.vertex.spirv = cover(0xf0);
    request.depth = Some(DepthSpec {
        target: TargetSpec {
            address: AT,
            width: SIDE,
            height: SIDE,
            format: vk::Format::D32_SFLOAT,
        },
        clear: Some(0.25),
        stencil_clear: None,
    });
    (request.depth_test.test, request.depth_test.compare) = (true, 1);
    (request.viewport.min_depth, request.viewport.max_depth) = (least, greatest);
    device.draw(&request).expect("the draw");
    let found = device.read_target(color, SIDE, SIDE).expect("read");
    let found = found.expect("a drawn target");
    let texels = found.as_chunks::<4>().0;
    assert_eq!(texels.len() as u32, SIDE * SIDE);
    let first = texels[0];
    assert!(texels.iter().all(|texel| *texel == first), "one value");
    match first {
        [255, 0, 0, 255] => true,
        [0, 0, 0, 0] => false,
        other => panic!("neither red nor empty: {other:?}"),
    }
}

/// From 0 to 1 the depth is 0.5, which isn't drawn. From -1 to 1 it is 0.0, which is. In each
/// order, and again when both pipelines are kept, each draw has its own range.
#[test]
fn draws_that_differ_only_in_their_depth_range_have_their_own_pipelines() {
    let Some(first) = device() else { return };
    assert!(first.context.supported.unrestricted_depth_range);
    drop(first);
    let (ps4, ps5) = (([0.0, 1.0], false), ([-1.0, 1.0], true));
    for order in [[ps4, ps5, ps4, ps5], [ps5, ps4, ps5, ps4]] {
        let mut device = device().expect("a device");
        for (color, (range, wanted)) in (0x10_0000..).step_by(0x1_0000).zip(order) {
            assert_eq!(drawn(&mut device, color, range), wanted, "{range:?}");
        }
    }
}
