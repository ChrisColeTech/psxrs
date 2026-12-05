use ash::vk::Format as F;

use super::{four_byte_texels, read_back_bytes};

/// A whole-target read-back copies four bytes, or one for the one-channel formats.
#[test]
fn a_read_back_copies_the_texels_own_bytes() {
    assert_eq!(read_back_bytes(F::B8G8R8A8_UNORM), Some(4));
    assert_eq!(read_back_bytes(F::R8_UNORM), Some(1));
    assert_eq!(read_back_bytes(F::A8_UNORM_KHR), Some(1));
    for other in [F::R16G16B16A16_SFLOAT, F::R16_SFLOAT, F::D32_SFLOAT_S8_UINT] {
        assert_eq!(read_back_bytes(other), None, "{other:?}");
    }
}

/// Only the listed formats count as four bytes a texel.
#[test]
fn other_formats_are_not_four_bytes_a_texel() {
    let four = [
        F::R8G8B8A8_UNORM,
        F::R8G8B8A8_SRGB,
        F::B8G8R8A8_UNORM,
        F::B8G8R8A8_SRGB,
        F::R32_SFLOAT,
        F::R16G16_SFLOAT,
        F::R16G16_UINT,
    ];
    for format in four {
        assert!(four_byte_texels(format), "{format:?}");
    }
    let others = [
        F::R32G32_SFLOAT,
        F::R16G16B16A16_SFLOAT,
        F::R32G32B32A32_SFLOAT,
        F::R16_SFLOAT,
        F::R8_UNORM,
        F::D32_SFLOAT_S8_UINT,
        F::UNDEFINED,
    ];
    for format in others {
        assert!(!four_byte_texels(format), "{format:?}");
    }
}
