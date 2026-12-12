//! **Diagnostic, never for play** (docs/waves/D2.md, `PSXRS_DIAG_RECORD_DEVICE`): level 0 of a
//! drawn target (its colour, depth or stencil) or of a kept stored image, read without letting
//! it go, so a compute record can hold what the device drew where guest memory holds nothing
//! (docs/16 §5.2: on gfx7 a drawn target lives only in the device).

use ash::vk;

use super::super::RenderDevice;
use super::super::targets::target_read::copy_layers;
use super::stored_read::read_levels;
use crate::model::Error;
use crate::services::flushes::Flush;

/// The bytes of a colour texel of `format` a copy writes, for the formats a G-buffer uses;
/// `None` for any other (the read is then refused, not guessed).
pub(in crate::services::platform::render) fn colour_bytes(format: vk::Format) -> Option<u64> {
    use vk::Format as F;
    let bytes = match format {
        F::R8_UNORM | F::R8_UINT | F::R8_SNORM | F::A8_UNORM_KHR => 1,
        F::R8G8_UNORM | F::R8G8_SNORM | F::R16_SFLOAT | F::R16_UNORM | F::R16_UINT => 2,
        F::R8G8B8A8_UNORM | F::R8G8B8A8_SRGB | F::R8G8B8A8_SNORM | F::R8G8B8A8_UINT => 4,
        F::B8G8R8A8_UNORM | F::B8G8R8A8_SRGB | F::A2B10G10R10_UNORM_PACK32 => 4,
        F::A2R10G10B10_UNORM_PACK32 | F::B10G11R11_UFLOAT_PACK32 => 4,
        F::R32_SFLOAT | F::R32_UINT | F::R16G16_SFLOAT | F::R16G16_UNORM | F::R16G16_UINT => 4,
        F::R16G16_SNORM => 4,
        F::R16G16B16A16_SFLOAT | F::R16G16B16A16_UNORM | F::R16G16B16A16_UINT => 8,
        F::R32G32_SFLOAT | F::R32G32_UINT => 8,
        F::R32G32B32A32_SFLOAT | F::R32G32B32A32_UINT => 16,
        _ => return None,
    };
    Some(bytes)
}

impl RenderDevice {
    /// Level 0 of the target at `address` as tight rows: its stencil plane (a byte a texel)
    /// when `stencil`, else its depth (four bytes) or colour. The target stays. `None` when
    /// the device keeps no target there, or none with that plane.
    pub fn diag_read_target(
        &mut self,
        address: u64,
        stencil: bool,
    ) -> Result<Option<(Vec<u8>, u64)>, Error> {
        self.diag_read_layers(address, stencil, 1)
    }

    /// `diag_read_target` of the target's first `layers` layers, one after the other (a
    /// target has `TargetSpec::layers` of them).
    pub fn diag_read_layers(
        &mut self,
        address: u64,
        stencil: bool,
        layers: u32,
    ) -> Result<Option<(Vec<u8>, u64)>, Error> {
        self.finish(Flush::TargetShown)?;
        let Some(target) = self.targets.get(&address) else {
            return Ok(None);
        };
        let held = target.image.aspect;
        let (aspect, texel) = match stencil {
            true if held.contains(vk::ImageAspectFlags::STENCIL) => {
                (vk::ImageAspectFlags::STENCIL, 1)
            }
            true => return Ok(None),
            false if held.contains(vk::ImageAspectFlags::DEPTH) => (vk::ImageAspectFlags::DEPTH, 4),
            false => {
                let format = target.spec.format;
                let Some(texel) = colour_bytes(format) else {
                    let text = format!("a diagnostic read of a target of format {format:?}");
                    return Err(Error::Unsupported(text));
                };
                (vk::ImageAspectFlags::COLOR, texel)
            }
        };
        let extent = vk::Extent2D {
            width: target.spec.width,
            height: target.spec.height,
        };
        let read = (aspect, texel);
        let texels = copy_layers(self, address, &[extent], read, layers.max(1))?;
        Ok(Some((texels, texel)))
    }

    /// Level 0 of the stored image kept at `address`, `texel` bytes a texel; the device keeps
    /// it. `None` when it keeps none there.
    pub fn diag_read_stored(&mut self, address: u64, texel: u64) -> Result<Option<Vec<u8>>, Error> {
        let Some(mut stored) = self.held.stored.remove(&address) else {
            return Ok(None);
        };
        let key = stored.key;
        let read = read_levels(self, &mut stored.image, &key, texel);
        self.held.stored.insert(address, stored);
        Ok(read?.into_iter().next())
    }
}
