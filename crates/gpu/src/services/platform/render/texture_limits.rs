//! Whether the device can have a texture's image at all.

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::renderer::request::TextureKey;

/// Refuses an image the device cannot have: a format it does not sample, or a size past its
/// limits.
pub(super) fn check(context: &Context, key: &TextureKey) -> Result<(), Error> {
    let kind = match key.volume {
        true => vk::ImageType::TYPE_3D,
        false => vk::ImageType::TYPE_2D,
    };
    let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
    // SAFETY: the physical device belongs to the live instance; the rest are values.
    let limits = unsafe {
        context
            .instance
            .get_physical_device_image_format_properties(
                context.physical,
                key.format,
                kind,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
    };
    let surface = &key.surface;
    let fits = limits.is_ok_and(|limits| {
        let most = limits.max_extent;
        surface.width <= most.width
            && surface.height <= most.height
            && surface.depth <= most.depth
            && surface.levels <= limits.max_mip_levels
            && surface.layers <= limits.max_array_layers
    });
    match fits {
        true => Ok(()),
        false => Err(Error::Unsupported(format!(
            "this device has no {:?} texture of {surface:?} (at {:#x})",
            key.format, key.address
        ))),
    }
}
