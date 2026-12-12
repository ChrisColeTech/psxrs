#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a target made from a record's texels holds exactly them, each
//! plane, and a plane of another size is refused before any copy.

use ash::vk;

use super::super::super::requests::{AT, SIDE, device};
use crate::services::renderer::request::TargetSpec;

fn spec(address: u64, format: vk::Format) -> TargetSpec {
    TargetSpec {
        address,
        width: SIDE,
        height: SIDE,
        format,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    }
}

#[test]
fn a_written_colour_target_reads_back_the_same() {
    let Some(mut device) = device() else { return };
    let count = (SIDE * SIDE) as usize;
    let formats = [
        (vk::Format::R8G8B8A8_UNORM, 4),
        (vk::Format::R16G16B16A16_SFLOAT, 8),
    ];
    for (place, (format, texel)) in (0..).zip(formats) {
        let at = AT + place * 0x10_0000;
        let texels: Vec<u8> = (0..count * texel).map(|it| (it * 7 + 3) as u8).collect();
        let spec = spec(at, format);
        device
            .diag_write_target(spec, false, &texels, &[])
            .expect("written");
        assert_eq!(device.diag_target(at), Some((spec, false)));
        let read = device.diag_read_target(at, false).expect("read");
        assert_eq!(read, Some((texels, texel as u64)), "{format:?}");
    }
}

#[test]
fn a_layered_target_is_read_a_layer_after_the_other() {
    let Some(mut device) = device() else { return };
    let count = (SIDE * SIDE) as usize;
    let texels: Vec<u8> = (0..count).map(|it| (it * 5 + 1) as u8).collect();
    let mut spec = spec(AT + 0x40_0000, vk::Format::R8_UNORM);
    spec.layers = 2;
    device
        .diag_write_target(spec, false, &texels, &[])
        .expect("written");
    let one = device.diag_read_target(spec.address, false).expect("read");
    assert_eq!(one, Some((texels.clone(), 1)));
    let both = device.diag_read_layers(spec.address, false, 2);
    let (both, texel) = both.expect("read").expect("a target");
    assert_eq!((both.len(), texel), (2 * count, 1));
    assert_eq!(both[..count], texels[..], "the first layer leads");
}

#[test]
fn a_written_depth_target_reads_back_both_planes() {
    let Some(mut device) = device() else { return };
    let count = (SIDE * SIDE) as usize;
    let depth: Vec<u8> = (0..count)
        .flat_map(|it| (it as f32 / count as f32).to_le_bytes())
        .collect();
    let stencil: Vec<u8> = (0..count).map(|it| (it % 251) as u8).collect();
    let spec = spec(AT, vk::Format::D32_SFLOAT_S8_UINT);
    device
        .diag_write_target(spec, true, &depth, &stencil)
        .expect("written");
    assert_eq!(device.diag_target(AT), Some((spec, true)));
    let read = device.diag_read_target(AT, false).expect("read depth");
    assert_eq!(read, Some((depth, 4)));
    let read = device.diag_read_target(AT, true).expect("read stencil");
    assert_eq!(read, Some((stencil, 1)));
}

#[test]
fn a_plane_of_another_size_is_refused() {
    let Some(mut device) = device() else { return };
    let spec = spec(AT, vk::Format::R8G8B8A8_UNORM);
    let error = device
        .diag_write_target(spec, false, &[0; 12], &[])
        .expect_err("too few bytes");
    let text = error.to_string();
    assert!(text.contains("12 bytes for the COLOR plane"), "{text}");
}
