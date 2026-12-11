#![allow(clippy::expect_used)]

//! A dispatch that stores to a drawn SRGB target (GTA VI's mip-chain downsample, run p13): the
//! store goes through the target's UNORM view, which the image is made able to take with
//! extended usage. Opt-in (`PSXRS_VULKAN=1`); run with the validation layer.

use ash::vk;

use super::super::super::requests::{AT, RED, SIDE, device, draw};
use super::shown_target;
use crate::model::descriptors::Texture;
use crate::services::platform::{Compute, DispatchImage, DispatchRun};
use crate::services::renderer::request::{StoredKey, TextureView};

#[path = "stored_larger.rs"]
mod larger;

/// A compute module that writes (1, 0, 0, 1) to texel (0, 0) of the `Rgba8` storage image at
/// set 0, binding 0.
const MODULE: &[u32] = &[
    0x0723_0203,
    0x0001_0000,
    0,
    18,
    0,
    0x0002_0011,
    1,
    0x0003_000e,
    0,
    1,
    0x0005_000f,
    5,
    1,
    0x6e69_616d,
    0,
    0x0006_0010,
    1,
    17,
    1,
    1,
    1,
    0x0004_0047,
    7,
    34,
    0,
    0x0004_0047,
    7,
    33,
    0,
    0x0002_0013,
    2,
    0x0003_0021,
    3,
    2,
    0x0003_0016,
    4,
    32,
    0x0009_0019,
    5,
    4,
    1,
    0,
    0,
    0,
    2,
    4,
    0x0004_0020,
    6,
    0,
    5,
    0x0004_003b,
    6,
    7,
    0,
    0x0004_0015,
    8,
    32,
    1,
    0x0004_0017,
    9,
    8,
    2,
    0x0004_0017,
    10,
    4,
    4,
    0x0004_002b,
    8,
    11,
    0,
    0x0004_002b,
    4,
    13,
    0x3f80_0000,
    0x0004_002b,
    4,
    14,
    0,
    0x0005_002c,
    9,
    12,
    11,
    11,
    0x0007_002c,
    10,
    15,
    13,
    14,
    14,
    13,
    0x0005_0036,
    2,
    1,
    0,
    3,
    // OpLabel, OpLoad the image, OpImageWrite, OpReturn, OpFunctionEnd.
    0x0002_00f8,
    16,
    0x0004_003d,
    5,
    17,
    7,
    0x0004_0063,
    17,
    12,
    15,
    0x0001_00fd,
    0x0001_0038,
];

/// A T# of the 8_8_8_8 data format in number type `number`, at level 1 alone.
fn texture(number: u32) -> Texture {
    let mut texture = Texture::from_words([
        0x100,
        10 << 20 | number << 26,
        63 | 63 << 14,
        0xfac,
        0,
        0,
        0,
        0,
    ]);
    (texture.base_level, texture.last_level) = (1, 1);
    texture
}

fn stores(number: u32) -> DispatchImage {
    let key = StoredKey {
        address: AT,
        format: vk::Format::R8G8B8A8_UNORM,
        extent: vk::Extent3D {
            width: SIDE,
            height: SIDE,
            depth: 1,
        },
        volume: false,
        line: false,
        levels: 2,
        layers: 1,
    };
    DispatchImage {
        binding: 0,
        element: 0,
        key,
        view: TextureView {
            kind: vk::ImageViewType::TYPE_2D,
            channels: vk::ComponentMapping::default(),
            levels: (1, 1),
            layers: (0, 1),
        },
        stored: true,
        read: false,
        atomic: false,
        target: Some(texture(number)),
        texels: None,
    }
}

fn run(spirv: &[u32]) -> DispatchRun<'_> {
    DispatchRun {
        spirv,
        bindings: &[],
        memories: &[],
        groups: [1, 1, 1],
        samplers: &[],
        arrays: &[],
    }
}

#[test]
fn a_store_reaches_an_srgb_target_through_its_unorm_view() {
    let Some(mut device) = device() else { return };
    let mut request = draw((AT, SIDE), RED, SIDE);
    let target = &mut request.color_mut().target;
    (target.format, target.levels) = (vk::Format::R8G8B8A8_SRGB, 2);
    device.draw(&request).expect("drawn");
    let mut compute = Compute::create(device.context.clone()).expect("compute");
    // Number type 0 is UNORM: the raw bytes of an SRGB target.
    device
        .dispatch(&mut compute, run(MODULE), &[stores(0)])
        .expect("the store");
    let taken = device.take_target(AT).expect("taken").expect("a target");
    let level_1 = &taken[(SIDE * SIDE * 4) as usize..];
    assert_eq!(level_1[..4], [255, 0, 0, 255], "the stored texel");
    assert!(level_1[4..].iter().all(|byte| *byte == 0), "the rest");
    assert!(
        taken[..(SIDE * SIDE * 4) as usize]
            .chunks(4)
            .all(|it| it == [255, 0, 0, 255])
    );
}

#[test]
fn a_store_through_the_srgb_view_is_refused_by_name() {
    let Some(mut device) = device() else { return };
    let mut request = draw((AT, SIDE), RED, SIDE);
    let target = &mut request.color_mut().target;
    (target.format, target.levels) = (vk::Format::R8G8B8A8_SRGB, 2);
    device.draw(&request).expect("drawn");
    let mut compute = Compute::create(device.context.clone()).expect("compute");
    // Number type 9 is SRGB: no storage image of it.
    let error = device
        .dispatch(&mut compute, run(MODULE), &[stores(9)])
        .expect_err("refused");
    let text = error.to_string();
    assert!(text.contains("which the device can't store to"), "{text}");
}

/// A T# of one 32-bit integer channel over the 8_8_8_8 target (run p15's mip reader) is read
/// through an `R32_UINT` view of the image, which the format list names.
#[test]
fn a_32_bit_integer_view_reads_an_srgb_targets_bytes() {
    let Some(mut device) = device() else { return };
    let mut request = draw((AT, SIDE), RED, SIDE);
    let target = &mut request.color_mut().target;
    (target.format, target.levels) = (vk::Format::R8G8B8A8_SRGB, 2);
    device.draw(&request).expect("drawn");
    let (mut read, mut words) = (stores(4), texture(4));
    (read.stored, words.data_format) = (false, 4);
    read.target = Some(words);
    let held = device.targets.remove(&AT).expect("the target");
    let view = shown_target(&device.context, &held, &held.image, (&read, &words)).expect("a view");
    assert_ne!(view.handle, vk::ImageView::null());
}
