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

/// Where each level's texels start in a staging buffer.
const LEVEL_ALIGNMENT: usize = 16;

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
/// those levels alone (a store reaches the T#'s first level), with no channel selects.
pub(super) fn view(
    image: &Image,
    key: &StoredKey,
    wanted: &DispatchImage,
) -> Result<Arc<ImageView>, Error> {
    let shown = &wanted.view;
    let view = match wanted.stored {
        false => shown_view(shown, key.format),
        true => {
            let color = vk::ImageAspectFlags::COLOR;
            let (plain, levels) = (vk::ComponentMapping::default(), (shown.levels.0, 1));
            ViewKey::new(shown.kind, key.format, plain, color, levels, shown.layers)
        }
    };
    image.sampled_view(view)
}
