#![allow(clippy::expect_used)]

use ash::vk::{self, ComponentSwizzle as C, Format as F};

use super::{target_view, view_family};
use crate::model::descriptors::Texture;

/// A 64 x 64 T# of data format `data` and number type `number`, its selects red, green, blue,
/// alpha.
fn texture(data: u32, number: u32) -> Texture {
    Texture::from_words([
        0x100,
        data << 20 | number << 26,
        63 | 63 << 14,
        0xfac,
        0,
        0,
        0,
        0,
    ])
}

fn selects(mapping: vk::ComponentMapping) -> [C; 4] {
    [mapping.r, mapping.g, mapping.b, mapping.a]
}

#[test]
fn a_target_is_made_viewable_in_its_data_formats_number_types() {
    assert_eq!(
        view_family(F::R8G8B8A8_UNORM),
        [
            F::R8G8B8A8_UNORM,
            F::R8G8B8A8_SNORM,
            F::R8G8B8A8_SRGB,
            F::R8G8B8A8_UINT,
            F::R8G8B8A8_SINT,
            F::R32_UINT,
            F::R32_SINT
        ]
    );
    // The same four bytes read as one integer word (GTA VI's mip-chain reader, run p15).
    let (format, _) = target_view(&texture(4, 4), F::R8G8B8A8_SRGB).expect("a view");
    assert_eq!(format, F::R32_UINT);
    let (format, _) = target_view(&texture(4, 4), F::B8G8R8A8_UNORM).expect("a view");
    assert_eq!(format, F::R32_UINT);
    assert!(view_family(F::R32_UINT).is_empty(), "no family of its own");
    let (format, _) = target_view(&texture(10, 4), F::R8G8B8A8_SRGB).expect("a view");
    assert_eq!(
        format,
        F::R8G8B8A8_UINT,
        "an integer read of an SRGB target"
    );
    let (format, _) = target_view(&texture(10, 5), F::B8G8R8A8_UNORM).expect("a view");
    assert_eq!(format, F::B8G8R8A8_SINT);
    assert!(view_family(F::B8G8R8A8_SRGB).contains(&F::B8G8R8A8_UNORM));
    assert!(view_family(F::R32_SFLOAT).is_empty());
    assert!(view_family(F::D32_SFLOAT).is_empty());
}

/// GTA VI's SRGB T# over its UNORM scene target: the device decodes SRGB.
#[test]
fn an_srgb_texture_views_a_unorm_target_as_srgb() {
    let (format, channels) = target_view(&texture(10, 9), F::R8G8B8A8_UNORM).expect("a view");
    assert_eq!(format, F::R8G8B8A8_SRGB);
    assert_eq!(selects(channels), [C::R, C::G, C::B, C::A]);
    let (format, _) = target_view(&texture(10, 0), F::R8G8B8A8_SRGB).expect("a view");
    assert_eq!(format, F::R8G8B8A8_UNORM, "raw bytes of an SRGB target");
    let (format, _) = target_view(&texture(10, 0), F::R8G8B8A8_UNORM).expect("a view");
    assert_eq!(format, F::R8G8B8A8_UNORM, "its own");
}

/// A BGRA target keeps its order: the view is BGRA in the T#'s number type, and a select of
/// the first channel in memory reads blue.
#[test]
fn a_bgra_target_is_viewed_in_its_order() {
    let (format, channels) = target_view(&texture(10, 9), F::B8G8R8A8_UNORM).expect("a view");
    assert_eq!(format, F::B8G8R8A8_SRGB);
    assert_eq!(selects(channels), [C::B, C::G, C::R, C::A]);
}

/// A T# of another data format, or one with no device format, keeps the target's own format,
/// as before.
#[test]
fn other_textures_keep_the_targets_format() {
    let (format, _) = target_view(&texture(4, 7), F::R8G8B8A8_UNORM).expect("a view");
    assert_eq!(format, F::R8G8B8A8_UNORM);
    let (format, _) = target_view(&texture(10, 7), F::R8G8B8A8_UNORM).expect("a view");
    assert_eq!(format, F::R8G8B8A8_UNORM);
    let (format, _) = target_view(&texture(10, 9), F::R32_SFLOAT).expect("a view");
    assert_eq!(format, F::R32_SFLOAT);
}
