#![allow(clippy::expect_used)]

//! The size of a read-back. Nothing here uses a device: a copy into a buffer that is too
//! small is never made.

use ash::vk;

use super::read_bytes;

/// A target of eight bytes a texel (`R32G32_SFLOAT`) is refused by name. It used to get a
/// buffer for four, half of what the copy writes.
#[test]
fn only_targets_of_four_bytes_a_texel_are_read_back() {
    let (width, height) = (64, 32);
    let extent = vk::Extent2D { width, height };
    let bytes = read_bytes(vk::Format::R32_SFLOAT, extent).expect("a size");
    assert_eq!(bytes, 64 * 32 * 4);
    for format in [vk::Format::R32G32_SFLOAT, vk::Format::R16_SFLOAT] {
        let error = read_bytes(format, extent).expect_err("refused").to_string();
        let named = format!("reading back a target of format {format:?}");
        assert!(error.contains(&named), "{format:?}: {error}");
    }
}
