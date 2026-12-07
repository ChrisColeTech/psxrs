#![allow(clippy::expect_used)]

//! Every colour and depth format a gfx10 target can have: the device's format, the texel bytes
//! that size its memory, or a refusal by name. With no device.

use ash::vk;
use vk::Format as F;

use super::super::depth_surface::device_format;
use super::scene::words::*;
use super::scene::{SIZE, TARGET, and, build, rectangle, refused};
use crate::model::draw_state::ColorTarget;
use crate::model::gfx10::surfaces::Format;
use crate::services::renderer::formats;

/// (data format, number type, component order) -> the device's format, if any, and the texel
/// bytes. Number types: 0 unorm, 1 snorm, 4 uint, 5 sint, 6 sRGB, 7 float.
type Row = ((u32, u32, u32), Option<F>, u32);

const COLOUR: [Row; 40] = [
    ((1, 0, 0), Some(F::R8_UNORM), 1),
    ((1, 1, 0), Some(F::R8_SNORM), 1),
    ((1, 6, 0), Some(F::R8_SRGB), 1),
    ((1, 0, 3), Some(F::A8_UNORM_KHR), 1),
    ((1, 0, 1), None, 1),
    ((1, 4, 0), None, 1),
    ((2, 0, 0), Some(F::R16_UNORM), 2),
    ((2, 1, 0), Some(F::R16_SNORM), 2),
    ((2, 7, 0), Some(F::R16_SFLOAT), 2),
    ((2, 5, 0), None, 2),
    ((3, 0, 0), Some(F::R8G8_UNORM), 2),
    ((3, 1, 0), Some(F::R8G8_SNORM), 2),
    ((3, 0, 1), None, 2),
    ((4, 7, 0), Some(F::R32_SFLOAT), 4),
    ((4, 4, 0), None, 4),
    ((5, 0, 0), Some(F::R16G16_UNORM), 4),
    ((5, 1, 0), Some(F::R16G16_SNORM), 4),
    ((5, 7, 0), Some(F::R16G16_SFLOAT), 4),
    ((6, 7, 0), Some(F::B10G11R11_UFLOAT_PACK32), 4),
    ((6, 0, 0), None, 4),
    ((7, 7, 0), None, 4),
    ((9, 0, 0), Some(F::A2B10G10R10_UNORM_PACK32), 4),
    ((9, 0, 1), Some(F::A2R10G10B10_UNORM_PACK32), 4),
    ((9, 4, 0), None, 4),
    ((10, 0, 0), Some(F::R8G8B8A8_UNORM), 4),
    ((10, 1, 0), Some(F::R8G8B8A8_SNORM), 4),
    ((10, 6, 0), Some(F::R8G8B8A8_SRGB), 4),
    ((10, 0, 1), Some(F::B8G8R8A8_UNORM), 4),
    ((10, 1, 1), Some(F::B8G8R8A8_SNORM), 4),
    ((10, 6, 1), Some(F::B8G8R8A8_SRGB), 4),
    ((10, 0, 2), None, 4),
    ((11, 7, 0), Some(F::R32G32_SFLOAT), 8),
    ((12, 0, 0), Some(F::R16G16B16A16_UNORM), 8),
    ((12, 1, 0), Some(F::R16G16B16A16_SNORM), 8),
    ((12, 7, 0), Some(F::R16G16B16A16_SFLOAT), 8),
    ((12, 7, 1), None, 8),
    ((14, 7, 0), Some(F::R32G32B32A32_SFLOAT), 16),
    ((16, 0, 2), Some(F::R5G6B5_UNORM_PACK16), 2),
    ((16, 0, 0), None, 2),
    ((19, 0, 2), None, 4),
];

#[test]
fn each_colour_format_is_the_device_s_or_refused_by_name() {
    for ((format, number_type, component_swap), wanted, bytes) in COLOUR {
        let target = ColorTarget {
            address: 0x1000,
            pitch: 64,
            height: 64,
            format,
            number_type,
            component_swap,
            tile_mode: None,
        };
        let row = (format, number_type, component_swap);
        match (formats::color(&target), wanted) {
            (Ok(found), Some(wanted)) => assert_eq!(found, wanted, "{row:?}"),
            (Err(error), None) => {
                let named = format!("data format {format}, number type {number_type}");
                assert!(error.to_string().contains(&named), "{row:?}: {error}");
            }
            (found, wanted) => panic!("{row:?}: {found:?}, wanted {wanted:?}"),
        }
        let layout = Format::Color {
            data: format,
            number: number_type,
            order: component_swap,
        };
        assert_eq!(layout.texel_bytes(), bytes, "{row:?}");
    }
}

/// (`DB_Z_INFO` format, a stencil plane) -> the device's format, and the depth texel bytes.
#[test]
fn each_depth_format_is_the_device_s_or_refused() {
    let rows = [
        ((0, false), None),
        ((1, false), Some(F::D16_UNORM)),
        ((1, true), None),
        ((2, false), None),
        ((3, false), Some(F::D32_SFLOAT)),
        ((3, true), Some(F::D32_SFLOAT_S8_UINT)),
    ];
    for ((depth, stencil), wanted) in rows {
        assert_eq!(device_format(depth, stencil), wanted, "{depth} {stencil}");
    }
    assert_eq!(Format::Depth(1).texel_bytes(), 2);
    assert_eq!(Format::Depth(3).texel_bytes(), 4);
}

/// The draw of `colored`, with this colour info word.
fn with_info(info: u32) -> Vec<Vec<u32>> {
    let draw = vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        pixel(super::scene::SOLID_AT, 2, 4, &[0; 4]),
        color(TARGET, SIZE, 27, 0),
    ];
    and(draw, context(0x31c, &[info]))
}

/// `CB_COLOR0_INFO`'s `BLEND_BYPASS` (bit 16, GTA VI's `0x50404` on an R8_UINT target, p26diag)
/// writes the target as it is, whatever the blend control says. The device draws integer
/// targets only once the pixel program exports integers (the shader crate's), so this shows on
/// a float one; the integer format is refused by name.
#[test]
fn a_target_that_bypasses_blending_is_written_as_it_is() {
    let with = |info: u32| and(with_info(info), context(0x1e0, &[1 << 30 | 0x0501_0505]));
    let made = build(&with(0x0005_0730)).expect("built").expect("pixels");
    assert!(!made.request.colors[0].blend.enabled, "bypassed");
    // Without the bypass it blends, so it reads what the new target held.
    refused(&with(0x0004_0730), &["uses what the target", "held"]);
    refused(&with(0x0005_0404), &["data format 1, number type 4"]);
}

/// GTA VI's `0x40730` (16_16_16_16 float, `ROUND_MODE`) is drawn; the info word's own rules
/// refuse DCC on other formats, unclamped normalized targets and `ROUND_MODE` on unorm.
#[test]
fn the_info_word_s_own_rules() {
    let made = build(&with_info(0x0004_0730))
        .expect("built")
        .expect("pixels");
    let color = made.request.color_target().expect("a colour target");
    assert_eq!(color.format, F::R16G16B16A16_SFLOAT);
    assert_eq!(made.targets[0].layout.format.texel_bytes(), 8);
    assert!(build(&with_info(0x0730)).is_ok());
    // o13: 10_11_11 float with `ROUND_MODE`.
    let packed = build(&with_info(0x0004_0718))
        .expect("built")
        .expect("pixels");
    let color = packed.request.color_target().expect("a colour target");
    assert_eq!(color.format, F::B10G11R11_UFLOAT_PACK32);
    refused(&with_info(0x1004_0730), &["format 12", "with DCC"]);
    refused(&with_info(0x0000_0028), &["format 10", "unclamped"]);
    refused(&with_info(0x0004_8028), &["0x31c"]);
    refused(&with_info(0x0000_8f28), &["data format 10, number type 7"]);
}
