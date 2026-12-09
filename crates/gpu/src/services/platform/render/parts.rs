//! A render target sampled through a texture smaller than it. Texture coordinates span the
//! texture's own width and height, but a target is padded to whole tiles (Neptunia x SK
//! samples its 1920 x 1088 targets as 1920 x 1080 textures); bound whole, the picture was
//! stretched by the padding and its last rows read the padding instead. The part the texture
//! shows is copied into an image of the texture's size for the draw, and that is what is
//! bound. Colour targets only: a sampled depth target is still bound whole.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use super::shared_parts::SharedParts;
use crate::constants::KEPT_PART_BYTES;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::resources::{Image, layers, transition};

/// The copy of a target's top-left part, its format, the target's guest address, and the
/// target's draws recorded when it was copied. Later draws of the batch may share the image.
pub(super) struct Part {
    pub image: Arc<Image>,
    pub format: vk::Format,
    pub source: u64,
    pub writes: u64,
}

/// Part images whose batches have finished, kept for later parts of the same format and size:
/// making and freeing one for each draw was most of a battle's releases (BATCH.md, W-BATCH CPU).
/// An image comes back here only in `release`, after its batch's fence, so no two draws that
/// may run together ever share one; and a part's copy writes all of it, from `UNDEFINED`,
/// before its draw samples it, so nothing it held before is ever seen.
pub(super) struct PartImages {
    free: Vec<(vk::Format, Image)>,
    bytes: u64,
    /// `KEPT_PART_BYTES`, or a test's own.
    limit: u64,
    /// The open batch's recorded parts (`shared_parts.rs`).
    pub shared: SharedParts,
}

impl Default for PartImages {
    fn default() -> Self {
        Self {
            free: Vec::new(),
            bytes: 0,
            limit: KEPT_PART_BYTES,
            shared: SharedParts::default(),
        }
    }
}

impl PartImages {
    /// A free image of the format and size, or a new one.
    fn take(&mut self, format: vk::Format, extent: vk::Extent2D) -> Option<Image> {
        let same = |(kept, image): &(vk::Format, Image)| *kept == format && image.extent == extent;
        let index = self.free.iter().position(same)?;
        let (_, image) = self.free.swap_remove(index);
        self.bytes -= image.bytes;
        Some(image)
    }

    /// Keeps a finished batch's part for a later one, while the kept ones stay within
    /// `KEPT_PART_BYTES`; past it, the image is freed. The draws that shared it let it go
    /// first (`objects::release`), so this is its last holder.
    pub fn give(&mut self, part: Part) {
        let Ok(image) = Arc::try_unwrap(part.image) else {
            return;
        };
        if self.bytes + image.bytes <= self.limit {
            self.bytes += image.bytes;
            self.free.push((part.format, image));
        }
    }
}

/// The view kind and layer range an array target a T# shows is sampled through; a 2D target's
/// one layer stays `REMAINING`.
pub(super) fn array_view(target: &Target, texture: &Texture) -> (vk::ImageViewType, (u32, u32)) {
    let layers = target.spec.layers;
    if layers <= 1 {
        return (vk::ImageViewType::TYPE_2D, (0, vk::REMAINING_ARRAY_LAYERS));
    }
    let first = texture.base_layer.min(layers - 1);
    let last = texture.last_layer.min(layers - 1);
    (vk::ImageViewType::TYPE_2D_ARRAY, (first, last - first + 1))
}

impl DrawObjects {
    /// The image the draw samples for `texture` over `target`: the target's own, or a copy of
    /// the part the texture shows (filled when the draw is recorded) in the `format` it is
    /// viewed in, which has the target's texel size (`target_view`): the copy keeps the bits.
    pub(super) fn shown_part<'a>(
        &'a mut self,
        target: &'a Target,
        texture: &Texture,
        format: vk::Format,
        images: &mut PartImages,
    ) -> Result<&'a Image, Error> {
        let color = vk::ImageAspectFlags::COLOR;
        let whole = target.image.extent;
        // An array target is sampled whole: its layers are the picture, not a part of it.
        if target.spec.layers > 1 {
            return Ok(&target.image);
        }
        let part = texture.part_of((whole.width, whole.height));
        let feedback = self.feedback.contains(&target.spec.address);
        let extent = match (part, feedback, target.image.aspect == color) {
            (Some((width, height)), _, true) => vk::Extent2D { width, height },
            // A draw that samples the target it draws into reads the copy made before it, so
            // the console's feedback order holds where a whole-target copy is needed.
            (_, true, true) => {
                let (width, height) = (
                    texture.width.min(whole.width),
                    texture.height.min(whole.height),
                );
                vk::Extent2D { width, height }
            }
            _ => return Ok(&target.image),
        };
        if let Some(shared) = images.shared.find(target, extent, format) {
            self.shared_parts.push(shared);
            let index = self.shared_parts.len() - 1;
            return Ok(&*self.shared_parts[index]);
        }
        let image = match images.take(format, extent) {
            Some(image) => image,
            None => {
                // Transfer source too, so a test can read a kept one back.
                let usage = vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC;
                Image::create(&self.context, format, extent, usage, color)?
            }
        };
        let index = self.parts.len();
        let source = target.spec.address;
        self.parts.push(Part {
            image: Arc::new(image),
            format,
            source,
            writes: target.writes,
        });
        Ok(&*self.parts[index].image)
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
        // copy and lies inside the target, whose texel size the copy's format shares.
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
