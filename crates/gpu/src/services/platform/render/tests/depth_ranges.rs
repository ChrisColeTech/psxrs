#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): two draws that differ only in their viewport's depth range, or
//! only in their depth clamp, on physical device 1. A PS4 viewport is held to 0 to 1, and is
//! what its depth is clamped to; a PS5 one may be -1 to 1 (`VK_EXT_depth_range_unrestricted`),
//! with a clamp of its own (`VK_EXT_depth_clamp_control`).

use ash::vk;

use super::RenderDevice;
use super::requests::{AT, RED, SIDE, cover, device, draw};
use crate::services::renderer::request::{DepthSpec, TargetSpec};

/// A viewport's depths, and the clamp's own.
type Depths = ([f32; 2], Option<[f32; 2]>);

/// Draws red at z/w = 0.5 where its depth is less than 0.25, and answers whether every pixel
/// was drawn (or none was).
fn drawn(device: &mut RenderDevice, color: u64, ([least, greatest], clamp): Depths) -> bool {
    let mut request = draw((color, SIDE), RED, SIDE);
    request.vertex.spirv = cover(0xf0);
    request.depth = Some(DepthSpec {
        target: TargetSpec {
            address: AT,
            width: SIDE,
            height: SIDE,
            format: vk::Format::D32_SFLOAT,
            levels: 1,
            level: 0,
            layers: 1,
            layer: 0,
        },
        clear: Some(0.25),
        stencil_clear: None,
        stencil_plane: None,
    });
    (request.depth_test.test, request.depth_test.compare) = (true, 1);
    (request.viewport.min_depth, request.viewport.max_depth) = (least, greatest);
    request.raster.depth_clamp = clamp.map(|clamp| clamp.map(f32::to_bits));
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

/// Draws one, the other, and both again when their pipelines are kept, in each order.
fn each_has_its_own(one: (Depths, bool), other: (Depths, bool)) {
    for order in [[one, other, one, other], [other, one, other, one]] {
        let mut device = device().expect("a device");
        for (color, (depths, wanted)) in (0x10_0000..).step_by(0x1_0000).zip(order) {
            assert_eq!(drawn(&mut device, color, depths), wanted, "{depths:?}");
        }
    }
}

/// From 0 to 1 the depth is 0.5, which isn't drawn. From -1 to 1 it is 0.0, which is.
#[test]
fn draws_that_differ_only_in_their_depth_range_have_their_own_pipelines() {
    let Some(first) = device() else { return };
    assert!(first.context.supported.unrestricted_depth_range);
    drop(first);
    each_has_its_own((([0.0, 1.0], None), false), (([-1.0, 1.0], None), true));
}

/// The depth is 0.0, which is drawn. One clamp leaves it, and another makes it 0.5, which
/// isn't drawn.
#[test]
fn draws_that_differ_only_in_their_depth_clamp_have_their_own_pipelines() {
    let Some(first) = device() else { return };
    assert!(first.context.supported.depth_clamp_control);
    drop(first);
    let clamped = |clamp| ([-1.0, 1.0], clamp);
    let half = (clamped(Some([0.5, 1.0])), false);
    each_has_its_own((clamped(None), true), half);
    each_has_its_own((clamped(Some([0.0, 1.0])), true), half);
}
