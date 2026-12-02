#![allow(clippy::expect_used)]

//! Which targets may be flipped. Nothing here uses a device: an invalid copy is never made.

use ash::vk::Format as F;

use super::check;

/// A target of another size a texel is refused, with its address and format. A flip used to
/// copy any colour target into the display's four-byte image.
#[test]
fn only_targets_of_four_bytes_a_texel_are_flipped() {
    for format in [F::B8G8R8A8_UNORM, F::R8G8B8A8_SRGB, F::R32_SFLOAT] {
        check(format, 0x1234).expect("four bytes a texel");
    }
    for format in [F::R32G32_SFLOAT, F::R16G16B16A16_SFLOAT, F::R16_SFLOAT] {
        let error = check(format, 0x1234).expect_err("refused").to_string();
        let named = format!("a flip of the target at 0x1234, whose format is {format:?}");
        assert!(error.contains(&named), "{format:?}: {error}");
    }
}
