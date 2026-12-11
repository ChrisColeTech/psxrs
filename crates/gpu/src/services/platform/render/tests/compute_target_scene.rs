//! Target contents with distinct logical and padded regions.
use super::{RenderDevice, SIDE, SOURCE, requests};
use crate::services::platform::DispatchImage;
use crate::services::renderer::compute_lane_images::LaneImages;
use crate::services::renderer::request::{DepthSpec, TargetSpec};
use ash::vk;

pub(super) fn refuse_conflicting_extent(device: &mut RenderDevice, found: LaneImages) {
    let read = &found.images[0];
    let alias = DispatchImage {
        binding: 99,
        element: 0,
        key: read.key,
        view: read.view,
        stored: true,
        read: false,
        atomic: false,
        target: read.target.map(|mut texture| {
            texture.width = SIDE;
            texture
        }),
        texels: None,
    };
    let mut aliased = found.images;
    aliased.push(alias);
    let refused: Result<(), _> = device.dispatch_with(&aliased, &found.samplers, |_, _| {
        panic!("conflicting storage extent must refuse before dispatch")
    });
    let error = refused.expect_err("storage alias refused");
    assert!(
        error.to_string().contains("aliases storage writes"),
        "{error}"
    );
    assert_eq!(
        device.sampled_target(SOURCE),
        Some(SOURCE),
        "owner returned on refusal"
    );
}

pub(super) fn program(stored: bool, layered: bool) -> Vec<u8> {
    let mut words = super::SAMPLE.to_vec();
    if layered {
        words.insert(0, 0x7e0c_02f2); // normalized array coordinate: layer 1
    }
    if stored {
        words.pop(); // after sampling and recording the old texel, store green at (0, 0)
        if layered {
            words.extend([0x7e08_0283, 0x7e0c_0281]); // store at x=3, layer 1
        }
        words.extend([
            0xc0ca_0140, // s_load_dwordx8 s[20:27], s[0:1], 0x40 (dword offset)
            0xbf8c_007f,
            0x7e00_0280,
            0x7e02_02f2,
            0x7e04_0280,
            0x7e06_02f2,
            if layered { 0x7e0a_0284 } else { 0x7e0a_0280 },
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

pub(super) fn mip_pixels(device: &mut RenderDevice) {
    let pixels = device
        .take_target(SOURCE)
        .expect("read all levels")
        .expect("target");
    assert!(
        pixels[..256].iter().all(|it| *it == 0),
        "untouched level zero"
    );
    assert_eq!(
        &pixels[256..260],
        &[0, 255, 0, 255],
        "level one storage write"
    );
    assert_eq!(&pixels[268..272], &[0, 0, 255, 255], "level one padding");
}

pub(super) fn untouched_layer(device: &mut RenderDevice) {
    let pixels = device
        .read_target(SOURCE, SIDE, SIDE)
        .expect("read layer zero")
        .expect("target");
    assert!(
        pixels.iter().all(|it| *it == 0),
        "writes must stay in layer one"
    );
}

pub(super) fn paint(
    device: &mut RenderDevice,
    depth: bool,
    right: u32,
    color: [f32; 4],
    level: u32,
    layered: bool,
) {
    let address = if depth { 0x3000 } else { SOURCE };
    let mut request = requests::draw((address, SIDE >> level), color, right >> level);
    for color in &mut request.colors {
        color.target.width = SIDE;
        color.target.height = SIDE;
        color.target.levels = level + 1;
        color.target.level = level;
        color.target.layers = if layered { 2 } else { 1 };
        color.target.layer = u32::from(layered);
    }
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
