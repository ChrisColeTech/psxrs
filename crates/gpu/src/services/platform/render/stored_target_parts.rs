//! Compute views of a target's logical rectangle. Read/write aliases share one cropped image,
//! copied back after dispatch; incompatible simultaneous extents refuse before execution.
use std::sync::Arc;

use ash::vk;

use super::stored_parts::Surface;
use super::stored_surfaces::Owned;
use crate::model::Error;
use crate::services::measured::draw_path::{self, Part as TimePart};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, Image, Parts};
use crate::services::renderer::textures::target_views::view_family;

#[path = "stored_target_bindings.rs"]
mod bindings;
pub(super) use bindings::bind;
#[path = "stored_target_transfer.rs"]
mod transfer;
pub(super) use transfer::finish;

pub(super) struct Part {
    /// Indices of this surface's bindings using the same logical rectangle.
    pub bindings: Vec<usize>,
    pub image: Image,
    pub stored: bool,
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
            let Some(texture) = wanted.target else {
                continue;
            };
            let whole = target.image.extent;
            let Some((width, height)) = texture.part_of((whole.width, whole.height)) else {
                continue;
            };
            let at = target.spec.address;
            if *stored
                && bindings.iter().any(|it| {
                    it.target.is_none_or(|t| {
                        t.width != texture.width
                            || t.height != texture.height
                            || t.base_level != texture.base_level
                    })
                })
            {
                let aliases: Vec<_> = bindings
                    .iter()
                    .map(|it| {
                        (
                            it.binding,
                            it.stored,
                            it.target.map(|t| (t.width, t.height, t.base_level)),
                        )
                    })
                    .collect();
                return Err(Error::Unsupported(format!(
                    "a compute target part at {at:#x} aliases storage writes in its dispatch: \
                     target {whole:?}, bindings (slot, stored, extent/level) {aliases:?}"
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
            let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
            if *stored {
                usage |= vk::ImageUsageFlags::TRANSFER_SRC
                    | super::stored_surfaces::storage_usage(context, target.spec.format);
            }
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
                stored: *stored,
            });
            any = true;
        }
    }
    if !any {
        return Ok(());
    }
    transfer::copy(context, commands, owned, false)
}
