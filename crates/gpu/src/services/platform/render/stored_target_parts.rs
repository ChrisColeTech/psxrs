//! Read-only compute views of a target's logical rectangle. Copies share one native target
//! owner and finish before dispatch; differing logical rectangles get separate sampled images.
use std::sync::Arc;

use ash::vk;

use super::stored_parts::Surface;
use super::stored_surfaces::Owned;
use crate::model::Error;
use crate::services::measured::draw_path::{self, Part as TimePart};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, Image, Parts, layers};
use crate::services::renderer::textures::target_views::view_family;

#[path = "stored_target_bindings.rs"]
mod bindings;
pub(super) use bindings::bind;

pub(super) struct Part {
    /// Indices of this surface's bindings using the same logical rectangle.
    pub bindings: Vec<usize>,
    pub image: Image,
}

pub(super) fn prepare(
    context: &Arc<Context>,
    commands: &mut Commands,
    surfaces: &[Surface<'_>],
    owned: &mut [Owned],
) -> Result<(), Error> {
    let _time = draw_path::scope(TimePart::ComputeTargetParts);
    let mut any = false;
    for ((_, bindings), surface) in surfaces.iter().zip(owned.iter_mut()) {
        let Owned::Target(target, stored, parts) = surface else {
            continue;
        };
        for (index, wanted) in bindings.iter().enumerate() {
            let Some(texture) = wanted.target.filter(|_| !wanted.stored) else {
                continue;
            };
            let whole = target.image.extent;
            let Some((width, height)) = texture.part_of((whole.width, whole.height)) else {
                continue;
            };
            let at = target.spec.address;
            if *stored {
                return Err(Error::Unsupported(format!(
                    "a compute target part at {at:#x} aliases storage writes in its dispatch"
                )));
            }
            if bindings.iter().any(|it| it.texels.is_some()) {
                return Err(Error::Unsupported(format!(
                    "a compute target part at {at:#x} aliases a guest upload"
                )));
            }
            if target.spec.layers != 1 || target.spec.levels != 1 || texture.base_level != 0 {
                return Err(Error::Unsupported(format!(
                    "a compute target part at {at:#x} with multiple levels or layers"
                )));
            }
            let extent = vk::Extent2D { width, height };
            if let Some(part) = parts.iter_mut().find(|part| part.image.extent == extent) {
                part.bindings.push(index);
                continue;
            }
            let layout = Parts {
                levels: 1,
                layers: 1,
                depth: None,
                line: false,
                views: view_family(target.spec.format),
            };
            let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
            let image = Image::with_parts(
                context,
                target.spec.format,
                extent,
                layout,
                usage,
                target.image.aspect,
            )?;
            draw_path::target_part(image.bytes);
            parts.push(Part {
                bindings: vec![index],
                image,
            });
            any = true;
        }
    }
    if !any {
        return Ok(());
    }
    // All work that wrote the targets completed in dispatch_with's finish. Copy all needed
    // rectangles in one submission. Commands::run fail-stops uncertain submitted ownership.
    commands.run(None, None, |command| {
        let src = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        let dst = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
        let aspects = [
            vk::ImageAspectFlags::COLOR,
            vk::ImageAspectFlags::DEPTH,
            vk::ImageAspectFlags::STENCIL,
        ];
        for surface in owned {
            let Owned::Target(target, _, parts) = surface else {
                continue;
            };
            if parts.is_empty() {
                continue;
            }
            target.image.transition(command, src);
            for part in parts {
                part.image.transition(command, dst);
                for aspect in aspects
                    .into_iter()
                    .filter(|aspect| target.image.aspect.contains(*aspect))
                {
                    let copy = [vk::ImageCopy::default()
                        .src_subresource(layers(aspect))
                        .dst_subresource(layers(aspect))
                        .extent(part.image.extent.into())];
                    // SAFETY: both images are live, the top-left rectangle fits the source,
                    // each region names one matching aspect, and run waits before either drops.
                    unsafe {
                        context.device.cmd_copy_image(
                            command,
                            target.image.image,
                            src,
                            part.image.image,
                            dst,
                            &copy,
                        );
                    }
                }
                part.image
                    .transition(command, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            }
        }
        Ok(())
    })
}
