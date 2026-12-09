//! A vertex attribute's buffer format as the device's. Each entry is a device format that
//! reads the console's bytes into the same floats; what has none is refused by name.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:14-78` (data and number
//! format numbers: 0 unorm, 1 snorm, 2 uscaled, 7 float).

use ash::vk;

use super::refuse;
use crate::model::Error;
use crate::model::descriptors::BufferView;

/// The bytes one element of a buffer data format takes, and its channels; 16 bytes of four, the
/// most, for a format psxrs doesn't draw (its draw is refused by name in `vertex`).
pub(in crate::services::renderer) fn element(data_format: u32) -> (u64, u32) {
    match data_format {
        1 => (1, 1),
        2 => (2, 1),
        3 => (2, 2),
        4 => (4, 1),
        5 => (4, 2),
        8..=10 => (4, 4),
        11 => (8, 2),
        12 => (8, 4),
        13 => (12, 3),
        _ => (16, 4),
    }
}

/// A vertex attribute's format, when it is no integer (`attributes`): the modules read floats.
pub(in crate::services::renderer) fn vertex(view: &BufferView) -> Result<vk::Format, Error> {
    use vk::Format as F;
    match (view.data_format, view.number_format) {
        (4, 7) => Ok(F::R32_SFLOAT),
        (11, 7) => Ok(F::R32G32_SFLOAT),
        (13, 7) => Ok(F::R32G32B32_SFLOAT),
        (14, 7) => Ok(F::R32G32B32A32_SFLOAT),
        (2, 7) => Ok(F::R16_SFLOAT),
        (5, 7) => Ok(F::R16G16_SFLOAT),
        (12, 7) => Ok(F::R16G16B16A16_SFLOAT),
        (1, 0) => Ok(F::R8_UNORM),
        (1, 1) => Ok(F::R8_SNORM),
        (3, 0) => Ok(F::R8G8_UNORM),
        (3, 1) => Ok(F::R8G8_SNORM),
        (10, 0) => Ok(F::R8G8B8A8_UNORM),
        (10, 1) => Ok(F::R8G8B8A8_SNORM),
        (10, 2) => Ok(F::R8G8B8A8_USCALED),
        (2, 0) => Ok(F::R16_UNORM),
        (2, 1) => Ok(F::R16_SNORM),
        (5, 0) => Ok(F::R16G16_UNORM),
        (5, 1) => Ok(F::R16G16_SNORM),
        (12, 0) => Ok(F::R16G16B16A16_UNORM),
        (12, 1) => Ok(F::R16G16B16A16_SNORM),
        // 2_10_10_10 stores alpha in the top two bits, R, G, B below it; 10_10_10_2 the
        // reverse (reference: shadPS4 `liverpool_to_vk.cpp:663-670`).
        (9, 0) => Ok(F::A2B10G10R10_UNORM_PACK32),
        (9, 1) => Ok(F::A2B10G10R10_SNORM_PACK32),
        (8, 0) => Ok(F::A2R10G10B10_UNORM_PACK32),
        (8, 1) => Ok(F::A2R10G10B10_SNORM_PACK32),
        (data, number) => refuse(format!(
            "a vertex attribute of data format {data}, number format {number} at {:#x}",
            view.address
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(data_format: u32, number_format: u32) -> BufferView {
        BufferView {
            address: 0x40,
            stride: 0,
            records: 0,
            data_format,
            number_format,
        }
    }

    /// Half floats read as the device's half floats; a format with no device equivalent is
    /// refused by name.
    #[test]
    fn half_floats_have_device_formats_and_others_are_named() {
        assert_eq!(vertex(&view(5, 7)).ok(), Some(vk::Format::R16G16_SFLOAT));
        assert_eq!(
            vertex(&view(12, 7)).ok(),
            Some(vk::Format::R16G16B16A16_SFLOAT)
        );
        let refused = vertex(&view(6, 7)).err().map(|error| error.to_string());
        let text = refused.unwrap_or_default();
        assert!(
            text.contains("data format 6, number format 7 at 0x40"),
            "{text}"
        );
    }
}
