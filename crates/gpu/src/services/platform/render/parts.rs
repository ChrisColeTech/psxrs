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
use crate::constants::KEPT_PART_BYTES;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::resources::{Image, layers, transition};

/// The copy of a target's top-left part, its format, and the target's guest address.
pub(super) struct Part {
    pub image: Image,
    pub format: vk::Format,
    pub source: u64,
}

/// Part images whose batches have finished, kept for later parts of the same format and size:
/// making and freeing one for each draw was most of a battle's releases (BATCH.md, W-BATCH CPU).
/// An image comes back here only in `release`, after its batch's fence, so no two draws that
/// may run together ever share one; and a part's copy writes all of it, from `UNDEFINED`,
/// before its draw samples it, so nothing it held before is ever seen.
pub(super) struct PartImages {
    free: Vec<Part>,
    bytes: u64,
    /// `KEPT_PART_BYTES`, or a test's own.
    limit: u64,
}

impl Default for PartImages {
    fn default() -> Self {
        Self {
            free: Vec::new(),
            bytes: 0,
            limit: KEPT_PART_BYTES,
        }
    }
}

impl PartImages {
    /// A free image of the format and size, or a new one.
    fn take(&mut self, target: &Target, extent: vk::Extent2D) -> Option<Image> {
        let format = target.spec.format;
        let same = |part: &Part| part.format == format && part.image.extent == extent;
        let index = self.free.iter().position(same)?;
        let part = self.free.swap_remove(index);
        self.bytes -= part.image.bytes;
        Some(part.image)
    }

    /// How many images are free.
    #[cfg(test)]
    pub fn free_count(&self) -> usize {
        self.free.len()
    }

    /// Keeps a finished batch's part for a later one, while the kept ones stay within
    /// `KEPT_PART_BYTES`; past it, the image is freed.
    pub fn give(&mut self, part: Part) {
        if self.bytes + part.image.bytes <= self.limit {
            self.bytes += part.image.bytes;
            self.free.push(part);
        }
    }
}

impl DrawObjects {
    /// The image the draw samples for `texture` over `target`: the target's own, or a copy of
    /// the part the texture shows (filled when the draw is recorded).
    pub(super) fn shown_part(
        &mut self,
        target: &Target,
        texture: &Texture,
        images: &mut PartImages,
    ) -> Result<vk::Image, Error> {
        let color = vk::ImageAspectFlags::COLOR;
        let whole = target.image.extent;
        let part = texture.part_of((whole.width, whole.height));
        let (Some((width, height)), true) = (part, target.image.aspect == color) else {
            return Ok(target.image.image);
        };
        let extent = vk::Extent2D { width, height };
        let format = target.spec.format;
        let image = match images.take(target, extent) {
            Some(image) => image,
            None => {
                // Transfer source too, so a test can read a kept one back.
                let usage = vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC;
                Image::create(&self.context, format, extent, usage, color)?
            }
        };
        let handle = image.image;
        let source = target.spec.address;
        self.parts.push(Part {
            image,
            format,
            source,
        });
        Ok(handle)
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

#[cfg(test)]
#[path = "tests/parts.rs"]
mod tests;
