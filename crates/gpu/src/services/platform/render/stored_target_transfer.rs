//! Ordered transfers for logical target images, including writeback of shared storage aliases.
use ash::vk;

use super::super::stored_surfaces::Owned;
use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, layers};

pub(in crate::services::platform::render::stored) fn finish(
    context: &Context,
    commands: &mut Commands,
    owned: &mut [Owned],
) -> Result<(), Error> {
    if !owned
        .iter()
        .any(|it| matches!(it, Owned::Target(_, _, parts) if parts.iter().any(|part| part.stored)))
    {
        return Ok(());
    }
    copy(context, commands, owned, true)
}

pub(super) fn copy(
    context: &Context,
    commands: &mut Commands,
    owned: &mut [Owned],
    writeback: bool,
) -> Result<(), Error> {
    // Previous draws/dispatches have completed. Commands::run waits and fail-stops uncertain
    // submissions, so neither the original image nor its temporary part can drop while in use.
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
            for part in parts.iter_mut().filter(|part| !writeback || part.stored) {
                let extent = part.image.extent;
                let (source, destination) = if writeback {
                    (&mut part.image, &mut target.image)
                } else {
                    (&mut target.image, &mut part.image)
                };
                source.transition(command, src);
                destination.transition(command, dst);
                for aspect in aspects
                    .into_iter()
                    .filter(|aspect| source.aspect.contains(*aspect))
                {
                    let region: Vec<_> = (0..part.levels)
                        .map(|level| {
                            let subresource =
                                layers(aspect).mip_level(level).layer_count(part.layers);
                            vk::ImageCopy::default()
                                .src_subresource(subresource)
                                .dst_subresource(subresource)
                                .extent(vk::Extent3D {
                                    width: (extent.width >> level).max(1),
                                    height: (extent.height >> level).max(1),
                                    depth: 1,
                                })
                        })
                        .collect();
                    // SAFETY: live matching images, one matching aspect, top-left region fits
                    // both images, and the synchronous submission retains both owners.
                    unsafe {
                        context.device.cmd_copy_image(
                            command,
                            source.image,
                            src,
                            destination.image,
                            dst,
                            &region,
                        );
                    }
                }
                destination.transition(command, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            }
        }
        Ok(())
    })
}
