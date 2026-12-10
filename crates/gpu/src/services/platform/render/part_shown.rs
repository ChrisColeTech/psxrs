//! The image a draw samples for a texture over a render target (`parts.rs`): the target's own,
//! or a copy of the part the texture shows.

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use super::parts::{Part, PartImages};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::resources::Image;
use std::sync::Arc;

impl DrawObjects {
    /// The image the draw samples for `texture` over `target`: the target's own, or a copy of
    /// the part the texture shows (filled when the draw is recorded) in the `format` it is
    /// viewed in, which has the target's texel size (`target_view`): the copy keeps the bits.
    /// `copy` forces a copy of the target's own texels even where no part is needed: a **depth**
    /// target the draw also attaches may not be sampled itself (Vulkan forbids sampling an
    /// attachment; Metal hangs on it, `docs/waves/M7.md` §23).
    pub(super) fn shown_part<'a>(
        &'a mut self,
        target: &'a Target,
        texture: &Texture,
        format: vk::Format,
        images: &mut PartImages,
        copy: bool,
    ) -> Result<&'a Image, Error> {
        let color = vk::ImageAspectFlags::COLOR;
        let whole = target.image.extent;
        // An array target is sampled whole: its layers are the picture, not a part of it.
        if target.spec.layers > 1 {
            return Ok(&target.image);
        }
        let part = texture.part_of((whole.width, whole.height));
        let feedback = self.feedback.contains(&target.spec.address);
        let extent = match (part, feedback, target.image.aspect == color, copy) {
            (Some((width, height)), _, true, _) => vk::Extent2D { width, height },
            // A draw that samples the target it draws into reads the copy made before it, so
            // the console's feedback order holds where a whole-target copy is needed.
            (_, true, true, _) => {
                let (width, height) = (
                    texture.width.min(whole.width),
                    texture.height.min(whole.height),
                );
                vk::Extent2D { width, height }
            }
            // A depth target's whole plane, or the part its texture shows.
            (Some((width, height)), _, _, _) => vk::Extent2D { width, height },
            (_, _, _, true) => whole,
            _ => return Ok(&target.image),
        };
        // A copy holds the depth plane alone: a texture over the stencil plane is not copied.
        if texture.address != target.spec.address {
            let at = texture.address;
            let what = format!("a draw that samples a copy of the stencil plane at {at:#x}");
            return Err(Error::Unsupported(what));
        }
        let aspect = target.image.aspect & !vk::ImageAspectFlags::STENCIL;
        if let Some(shared) = images.shared.find(target, extent, format, aspect) {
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
                Image::create(&self.context, format, extent, usage, aspect)?
            }
        };
        let index = self.parts.len();
        let source = target.spec.address;
        self.parts.push(Part {
            image: Arc::new(image),
            format,
            aspect,
            source,
            writes: target.writes,
        });
        Ok(&*self.parts[index].image)
    }
}
