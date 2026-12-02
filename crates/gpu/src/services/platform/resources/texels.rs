use ash::vk;

/// Whether a colour format's texels have four bytes. Read-backs and flips copy texels as four
/// bytes each, and refuse any other format by name. **A format that isn't listed here counts
/// as another**, so a new one is refused until it is known to have four.
pub(in crate::services::platform) fn four_byte_texels(format: vk::Format) -> bool {
    use vk::Format as F;
    matches!(
        format,
        F::R8G8B8A8_UNORM
            | F::R8G8B8A8_SRGB
            | F::B8G8R8A8_UNORM
            | F::B8G8R8A8_SRGB
            | F::R32_SFLOAT
            | F::R16G16_SFLOAT
            | F::R16G16_UINT
    )
}

#[cfg(test)]
#[path = "tests/texels.rs"]
mod tests;
