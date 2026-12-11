//! Target contents with distinct logical and padded regions.
use super::{RenderDevice, SIDE, SOURCE, requests};
use crate::services::renderer::request::{DepthSpec, TargetSpec};
use ash::vk;

pub(super) fn program(stored: bool) -> Vec<u8> {
    let mut words = super::SAMPLE.to_vec();
    if stored {
        words.pop(); // after sampling and recording the old texel, store green at (0, 0)
        words.extend([
            0xc0ca_0140, // s_load_dwordx8 s[20:27], s[0:1], 0x40 (dword offset)
            0xbf8c_007f,
            0x7e00_0280,
            0x7e02_02f2,
            0x7e04_0280,
            0x7e06_02f2,
            0x7e0a_0280,
            0xf020_1f00,
            0x0005_0004, // store through a separate T# with the same address
            0xbf81_0000,
        ]);
    }
    words.iter().flat_map(|it| it.to_le_bytes()).collect()
}

pub(super) fn stored_pixels(device: &mut RenderDevice, color: [f32; 4]) {
    let pixels = device
        .read_target(SOURCE, SIDE, SIDE)
        .expect("read")
        .expect("target");
    assert_eq!(&pixels[..4], &[0, 255, 0, 255], "storage write copied back");
    let unchanged: Vec<_> = color.iter().map(|it| (it * 255.0) as u8).collect();
    assert_eq!(&pixels[12..16], unchanged, "other logical pixels preserved");
    assert_eq!(&pixels[24..28], &[0, 0, 255, 255], "padding preserved");
}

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
