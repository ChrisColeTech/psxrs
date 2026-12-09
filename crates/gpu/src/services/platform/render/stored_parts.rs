//! A dispatch's device images (`stored.rs`): made for a whole surface, every level and layer;
//! the texels of every level copied in; and each binding's view of it.

use std::sync::Arc;

use ash::vk;

use super::super::RenderDevice;
use super::super::sets::shown_view;
use super::DispatchImage;
use crate::model::Error;
use crate::services::platform::compute_images::staged;
use crate::services::platform::context::Context;
use crate::services::platform::resources::{HostBuffer, Image, ImageView, Parts, ViewKey};
use crate::services::renderer::request::StoredKey;
use crate::services::renderer::textures::target_views::view_family;

/// Where each level's texels start in a staging buffer.
const LEVEL_ALIGNMENT: usize = 16;

/// A surface the dispatch binds, with its bindings.
pub(super) type Surface<'a> = (StoredKey, Vec<&'a DispatchImage>);

/// Each surface once, with its bindings. A drawn target's bindings may show it in several
/// number types; any other surface is bound as one key, at the largest level view its T#s
/// name, so one device image holds every level a dispatch writes (mip 0 and 1 of a surface).
pub(super) fn surfaces(images: &[DispatchImage]) -> Result<Vec<Surface<'_>>, Error> {
    let mut surfaces: Vec<Surface<'_>> = Vec::new();
    for wanted in images {
        let at = wanted.key.address;
        match surfaces.iter_mut().find(|it| it.0.address == at) {
            Some((key, bindings)) if wanted.target.is_none() && !has_target(bindings) => {
                if key.same_surface(&wanted.key) {
                    key.levels = key.levels.max(wanted.key.levels);
                    bindings.push(wanted);
                    continue;
                }
                let other = wanted.key;
                let text = format!(
                    "a dispatch that binds the image at {at:#x} as {key:?} and as {other:?}"
                );
                return Err(Error::Unsupported(text));
            }
            Some((_, bindings)) => bindings.push(wanted),
            None => surfaces.push((wanted.key, vec![wanted])),
        }
    }
    let diag = std::env::var_os("PSXRS_DIAG_WAVE_IMAGES").is_some();
    for (key, bindings) in &surfaces {
        if diag && bindings.len() > 1 {
            let at = key.address;
            eprintln!(
                "diag surface {at:#x} levels {} bindings {}",
                key.levels,
                bindings.len()
            );
        }
    }
    Ok(surfaces)
}

/// Whether a binding is a drawn target's (its key is the target's own surface).
fn has_target(bindings: &[&DispatchImage]) -> bool {
    bindings.iter().any(|it| it.target.is_some())
}

pub(super) fn new_image(
    device: &RenderDevice,
    key: &StoredKey,
    stored: bool,
) -> Result<Image, Error> {
    let color = vk::ImageAspectFlags::COLOR;
    let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
    if stored {
        let features = device.context.format_features(key.format);
        if !features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE) {
            let text = format!(
                "a dispatch that stores to an image of format {:?}",
                key.format
            );
            return Err(Error::Unsupported(text));
        }
        // Read back when its memory is used again (`stored_read.rs`).
        usage |= vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_SRC;
    }
    let extent = vk::Extent2D {
        width: key.extent.width,
        height: key.extent.height,
    };
    let parts = Parts {
        levels: key.levels,
        layers: key.layers,
        depth: key.volume.then_some(key.extent.depth),
        line: key.line,
        // An image atomic reaches 32-bit float texels through an `R32ui` view.
        // A draw may sample it in another number type of its family (`target_views.rs`).
        views: match (stored, key.format) {
            (true, vk::Format::R32_SFLOAT) => &[vk::Format::R32_UINT],
            (true, format) => view_family(format),
            (false, _) => &[],
        },
    };
    Image::with_parts(&device.context, key.format, extent, parts, usage, color)
}

/// A level's size in texels.
pub(super) fn level_extent(key: &StoredKey, level: u32) -> vk::Extent3D {
    let size = |whole: u32| (whole >> level).max(1);
    vk::Extent3D {
        width: size(key.extent.width),
        height: size(key.extent.height),
        depth: size(key.extent.depth),
    }
}

/// The part of every level and layer `level` names, as a copy region.
pub(super) fn level_layers(key: &StoredKey, level: u32) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .mip_level(level)
        .layer_count(key.layers)
}

/// Each level's texels, in one staging buffer, and where each goes.
pub(super) fn upload(
    context: &Arc<Context>,
    key: &StoredKey,
    levels: &[Vec<u8>],
) -> Result<(HostBuffer, Vec<vk::BufferImageCopy>), Error> {
    let (mut bytes, mut regions) = (Vec::new(), Vec::with_capacity(levels.len()));
    for (level, texels) in (0..).zip(levels) {
        bytes.resize(bytes.len().next_multiple_of(LEVEL_ALIGNMENT), 0);
        regions.push(
            vk::BufferImageCopy::default()
                .buffer_offset(bytes.len() as u64)
                .image_subresource(level_layers(key, level))
                .image_extent(level_extent(key, level)),
        );
        bytes.extend_from_slice(texels);
    }
    Ok((staged(context, &bytes)?, regions))
}

/// A binding's view: the levels and layers its T# shows; a stored one's is the first of
/// those levels alone (a store reaches the T#'s first level), with no channel selects; an
/// atomic one's has `R32ui` texels (Vulkan's only atomic format with 32-bit unsigned ones).
pub(super) fn view(
    device: &RenderDevice,
    image: &Image,
    key: &StoredKey,
    wanted: &DispatchImage,
) -> Result<Arc<ImageView>, Error> {
    let shown = &wanted.view;
    let atomic = (
        vk::Format::R32_UINT,
        vk::FormatFeatureFlags::STORAGE_IMAGE_ATOMIC,
    );
    let format = match wanted.atomic {
        true if !matches!(key.format, vk::Format::R32_UINT | vk::Format::R32_SFLOAT) => {
            let text = format!("an image atomic on an image of format {:?}", key.format);
            return Err(Error::Unsupported(text));
        }
        true if !device.context.format_features(atomic.0).contains(atomic.1) => {
            return Err(Error::Unsupported(
                "image atomics on a device without them".into(),
            ));
        }
        true => atomic.0,
        false => key.format,
    };
    let view = match wanted.stored {
        false => shown_view(shown, key.format),
        true => {
            let color = vk::ImageAspectFlags::COLOR;
            let (plain, levels) = (vk::ComponentMapping::default(), (shown.levels.0, 1));
            ViewKey::new(shown.kind, format, plain, color, levels, shown.layers)
        }
    };
    image.sampled_view(view)
}

#[cfg(test)]
#[path = "tests/stored_levels.rs"]
mod tests;
