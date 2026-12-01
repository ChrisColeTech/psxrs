use ash::vk::Format as F;

use super::four_byte_texels;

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
