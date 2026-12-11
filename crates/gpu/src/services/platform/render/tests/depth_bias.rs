#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a draw's depth bias (`Raster::depth_bias`). A float depth's
//! constant factor is in units of 2^-23 of the largest exponent of the primitive's depth (z of
//! 0.5 has its exponent at -1, so a unit is 2^-24), the slope factor is 0 for a flat triangle,
//! and the clamp limits the whole bias.

use ash::vk;

use super::RenderDevice;
use super::requests::{AT, RED, SIDE, cover, device, draw};
use crate::services::renderer::request::{DepthSpec, TargetSpec};

/// Draws red at z/w = 0.5 where its depth, after the bias, is less than 0.25 (the surface's
/// clear), and answers whether every pixel was drawn (or none was).
fn drawn(device: &mut RenderDevice, color: u64, bias: Option<[f32; 3]>) -> bool {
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
    request.raster.depth_bias = bias.map(|bias| bias.map(f32::to_bits));
    device.draw(&request).expect("the draw");
    let found = device.read_target(color, SIDE, SIDE).expect("read");
    let found = found.expect("a drawn target");
    let texels = found.as_chunks::<4>().0;
    let first = texels[0];
    assert!(texels.iter().all(|texel| *texel == first), "one value");
    match first {
        [255, 0, 0, 255] => true,
        [0, 0, 0, 0] => false,
        other => panic!("neither red nor empty: {other:?}"),
    }
}

/// A conservative draw (`Raster::conservative`, `VK_EXT_conservative_rasterization`) is made
/// and drawn with the validation layer on; it covers what the same draw without it covers
/// (a covering triangle's pixels all lie inside it).
#[test]
fn a_conservative_draw_is_made_and_covers_what_the_plain_one_does() {
    let Some(first) = device() else { return };
    assert!(first.context.supported.extras.conservative_raster);
    drop(first);
    let mut device = device().expect("a device");
    for (color, conservative) in [(0x10_0000, false), (0x11_0000, true)] {
        let mut request = draw((color, SIDE), RED, SIDE);
        request.vertex.spirv = cover(0xf0);
        request.raster.conservative = conservative;
        device.draw(&request).expect("the draw");
        let found = device.read_target(color, SIDE, SIDE).expect("read");
        let found = found.expect("a drawn target");
        let texels = found.as_chunks::<4>().0;
        assert!(
            texels.iter().all(|texel| *texel == [255, 0, 0, 255]),
            "{conservative}"
        );
    }
}

#[test]
fn a_bias_moves_the_depth_and_a_clamp_limits_it() {
    let Some(first) = device() else { return };
    drop(first);
    // -0.3 in units of 2^-24; the clamp 0.0 means none.
    let pull = -0.3 * 16_777_216.0;
    let cases = [
        (None, false),
        (Some([pull, 0.0, 0.0]), true),
        (Some([-pull, 0.0, 0.0]), false),
        // The clamp keeps the bias within -0.1: 0.5 - 0.1 is not below 0.25.
        (Some([pull, -0.1, 0.0]), false),
    ];
    for order in [cases.to_vec(), cases.into_iter().rev().collect::<Vec<_>>()] {
        let mut device = device().expect("a device");
        for (color, (bias, wanted)) in (0x10_0000..).step_by(0x1_0000).zip(order) {
            assert_eq!(drawn(&mut device, color, bias), wanted, "{bias:?}");
        }
    }
}
