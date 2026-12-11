//! Target contents with distinct logical and padded regions.
use super::{RenderDevice, SIDE, SOURCE, requests};
use crate::services::renderer::request::{DepthSpec, TargetSpec};
use ash::vk;

pub(super) fn paint(device: &mut RenderDevice, depth: bool, right: u32, color: [f32; 4]) {
    let address = if depth { 0x3000 } else { SOURCE };
    let mut request = requests::draw((address, SIDE), color, right);
    if depth {
        request.depth = Some(DepthSpec {
            clear: Some(color[0]),
            stencil_clear: Some(59),
            stencil_plane: Some(0x4000),
            ..DepthSpec::new(TargetSpec {
                address: SOURCE,
                width: SIDE,
                height: SIDE,
                format: vk::Format::D32_SFLOAT_S8_UINT,
                levels: 1,
                level: 0,
                layers: 1,
                layer: 0,
            })
        });
    }
    device.draw(&request).expect("paint target");
}
