//! A render target sampled through a texture smaller than it. Texture coordinates span the
//! texture's own width and height, but a target is padded to whole tiles (Neptunia x SK
//! samples its 1920 x 1088 targets as 1920 x 1080 textures); bound whole, the picture was
//! stretched by the padding and its last rows read the padding instead. The part the texture
//! shows is copied into an image of the texture's size for the draw, and that is what is
//! bound (`part_shown.rs`, which also copies a depth target a draw attaches and samples).

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::Target;
use super::shared_parts::SharedParts;
use crate::constants::KEPT_PART_BYTES;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::resources::{Image, layers, transition};

/// The copy of a target's top-left part, its format, the planes copied, the target's guest
/// address, and the target's draws recorded when it was copied. Later draws of the batch may
/// share the image.
pub(super) struct Part {
    pub image: Arc<Image>,
    pub format: vk::Format,
    /// `COLOR` for a colour target, `DEPTH` for a depth one (the stencil plane is never shown).
    pub aspect: vk::ImageAspectFlags,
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
    pub(super) fn take(&mut self, format: vk::Format, extent: vk::Extent2D) -> Option<Image> {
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

/// Fills the draw's parts from their targets, before the draw samples them.
pub(super) fn record(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    parts: &[Part],
    targets: &mut HashMap<u64, Target>,
    #[cfg(target_os = "macos")] mut map: Option<&mut super::recorder_map::Map>,
) -> Result<(), Error> {
    use vk::ImageLayout as Layout;
    let (reading, writing) = (Layout::TRANSFER_SRC_OPTIMAL, Layout::TRANSFER_DST_OPTIMAL);
    for part in parts {
        let target = targets
            .get_mut(&part.source)
            .ok_or_else(|| Error::Driver(format!("no render target at {:#x}", part.source)))?;
        target.image.transition(buffer, reading);
        let copy = part.image.image;
        transition(
            device,
            buffer,
            copy,
            part.aspect,
            Layout::UNDEFINED,
            writing,
        );
        let region = [vk::ImageCopy::default()
            .src_subresource(layers(part.aspect))
            .dst_subresource(layers(part.aspect))
            .extent(part.image.extent.into())];
        #[cfg(target_os = "macos")]
        let start = map.as_ref().map_or(0, |map| map.now());
        // SAFETY: both images are live and in the layouts named; the region is the whole
        // copy and lies inside the target, whose texel size the copy's format shares.
        unsafe {
            device.cmd_copy_image(buffer, target.image.image, reading, copy, writing, &region)
        };
        #[cfg(target_os = "macos")]
        if let Some(map) = map.as_deref_mut() {
            map.copy(start, part.source, target, &region[0]);
        }
        let sampled = Layout::SHADER_READ_ONLY_OPTIMAL;
        transition(device, buffer, copy, part.aspect, writing, sampled);
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/parts.rs"]
mod tests;
