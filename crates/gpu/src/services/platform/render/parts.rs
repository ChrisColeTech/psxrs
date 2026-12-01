//! A render target sampled through a texture smaller than it. Texture coordinates span the
//! texture's own width and height, but a target is padded to whole tiles (Neptunia x SK
//! samples its 1920 x 1088 targets as 1920 x 1080 textures); bound whole, the picture was
//! stretched by the padding and its last rows read the padding instead. The part the texture
//! shows is copied into an image of the texture's size for the draw, and that is what is
//! bound. Colour targets only: a sampled depth target is still bound whole.

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::resources::{Image, layers, transition};

/// The copy of a target's top-left part, and the target's guest address.
pub(super) struct Part {
    pub image: Image,
    pub source: u64,
}

impl DrawObjects {
    /// The view the draw samples for `texture` over `target`: the target's own, or a copy of
    /// the part the texture shows (filled when the draw is recorded).
    pub(super) fn shown_part(
        &mut self,
        target: &Target,
        texture: &Texture,
    ) -> Result<vk::ImageView, Error> {
        let color = vk::ImageAspectFlags::COLOR;
        let whole = target.image.extent;
        let part = texture.part_of((whole.width, whole.height));
        let (Some((width, height)), true) = (part, target.image.aspect == color) else {
            return Ok(target.image.view());
        };
        let extent = vk::Extent2D { width, height };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        let image = Image::create(&self.context, target.spec.format, extent, usage, color)?;
        let view = image.view();
        let source = target.spec.address;
        self.parts.push(Part { image, source });
        Ok(view)
    }
}

/// Fills the draw's parts from their targets, before the draw samples them.
pub(super) fn record(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    parts: &[Part],
    targets: &mut HashMap<u64, Target>,
) -> Result<(), Error> {
    use vk::ImageLayout as Layout;
    let color = vk::ImageAspectFlags::COLOR;
    let (reading, writing) = (Layout::TRANSFER_SRC_OPTIMAL, Layout::TRANSFER_DST_OPTIMAL);
    for part in parts {
        let target = targets
            .get_mut(&part.source)
            .ok_or_else(|| Error::Driver(format!("no render target at {:#x}", part.source)))?;
        target.image.transition(buffer, reading);
        let copy = part.image.image;
        transition(device, buffer, copy, color, Layout::UNDEFINED, writing);
        let region = [vk::ImageCopy::default()
            .src_subresource(layers(color))
            .dst_subresource(layers(color))
            .extent(part.image.extent.into())];
        // SAFETY: both images are live and in the layouts named; the region is the whole
        // copy and lies inside the target, whose format the copy shares.
        unsafe {
            device.cmd_copy_image(buffer, target.image.image, reading, copy, writing, &region)
        };
        let sampled = Layout::SHADER_READ_ONLY_OPTIMAL;
        transition(device, buffer, copy, color, writing, sampled);
    }
    Ok(())
}
