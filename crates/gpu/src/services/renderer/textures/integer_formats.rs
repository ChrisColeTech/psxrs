//! Stored images of integer texels: a dispatch's module takes their texels as integers
//! (`shader::TexelNumber`), so the device image and its view have the integer format.

use ash::vk;
use shader::TexelNumber;

/// The T# number types of integer texels.
const UINT: u32 = 4;
const SINT: u32 = 5;

/// What a stored image of `number` holds in a module.
pub(crate) fn texel_number(number: u32) -> TexelNumber {
    match number {
        UINT => TexelNumber::Unsigned,
        SINT => TexelNumber::Signed,
        _ => TexelNumber::Float,
    }
}

/// The format of a stored image of integer texels. reference-matched: rps5e
/// `ps5gpu/src/pipeline/sharps.rs:314-401`.
pub(super) fn integer_format(data: u32, number: u32) -> Option<vk::Format> {
    use vk::Format as F;
    Some(match (data, number) {
        (1, UINT) => F::R8_UINT,
        (1, SINT) => F::R8_SINT,
        (2, UINT) => F::R16_UINT,
        (2, SINT) => F::R16_SINT,
        (3, UINT) => F::R8G8_UINT,
        (3, SINT) => F::R8G8_SINT,
        (4, UINT) => F::R32_UINT,
        (4, SINT) => F::R32_SINT,
        (5, UINT) => F::R16G16_UINT,
        (5, SINT) => F::R16G16_SINT,
        (10, UINT) => F::R8G8B8A8_UINT,
        (10, SINT) => F::R8G8B8A8_SINT,
        (11, UINT) => F::R32G32_UINT,
        (11, SINT) => F::R32G32_SINT,
        (12, UINT) => F::R16G16B16A16_UINT,
        (12, SINT) => F::R16G16B16A16_SINT,
        (14, UINT) => F::R32G32B32A32_UINT,
        (14, SINT) => F::R32G32B32A32_SINT,
        _ => return None,
    })
}
