//! A texture over a depth target's stencil plane (`renderer/stencil_planes.rs`): bound as the
//! depth image's stencil aspect, in the image's own format, which a program that reads 8-bit
//! integer texels reads as the stencil byte. A texture at the target's own address shows the
//! depth plane alone, as before. reference-matched: shadPS4
//! `texture_cache/image_view.cpp:116-120` (an 8-bit T# over a depth-stencil image views its
//! stencil aspect, `renderer_vulkan/liverpool_to_vk.h:124-133`).

use ash::vk;

use super::RenderDevice;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::model::texture_format::element;

/// The aspect of a target's image (`image`, at `address`) that `texture` over it shows.
pub(super) fn shown_aspect(
    image: vk::ImageAspectFlags,
    address: u64,
    texture: &Texture,
) -> Result<vk::ImageAspectFlags, Error> {
    let stencil = vk::ImageAspectFlags::STENCIL;
    let at = texture.address;
    // Only a T# at a stencil plane names another address than a depth-stencil target's own
    // (`stencil_planes.rs`); any other texture shows the target as before.
    if at == address || !image.contains(stencil) {
        return Ok(image & !stencil);
    }
    // The plane holds a byte a texel; a T# of another texel size reads another layout.
    if element(texture.data_format) != Some((1, 1)) {
        return Err(Error::Unsupported(format!(
            "the stencil plane at {at:#x} read as data format {}",
            texture.data_format
        )));
    }
    Ok(stencil)
}

impl RenderDevice {
    /// The drawn target a dispatch's T# at `address` reads: the target there, or the depth
    /// target whose stencil plane it is, while that target has one.
    pub fn sampled_target(&self, address: u64) -> Option<u64> {
        if self.targets.contains_key(&address) {
            return Some(address);
        }
        let depth = self.held.planes.depth_of(address)?;
        let target = self.targets.get(&depth)?;
        let stencil = target.image.aspect.contains(vk::ImageAspectFlags::STENCIL);
        stencil.then_some(depth)
    }

    /// The format of the target at `address`, for a dispatch that stores to it.
    pub fn target_format(&self, address: u64) -> Option<vk::Format> {
        self.targets.get(&address).map(|it| it.spec.format)
    }
}

#[cfg(test)]
#[path = "tests/stencil_views.rs"]
mod tests;
