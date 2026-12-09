//! The storage images a draw's descriptor set binds (`sets.rs`): one a dispatch stored to,
//! one this draw's program stores to, and the device image a store to a render target uses.

use std::collections::HashMap;

use ash::vk;

use super::objects::DrawObjects;
use super::sets::shown_view;
use super::stored::Stored;
use super::targets::Target;
use crate::model::Error;
use crate::services::platform::resources::{Image, ViewKey};
use crate::services::renderer::request::{StoredImageSpec, StoredKey, TextureView};
use crate::services::renderer::textures::target_views::{target_view, view_family};

/// Prepares a draw before it is recorded (`record.rs`): its Global Data Share append counter
/// starts at zero, and each render target its pixel program stores to is moved to `GENERAL`.
pub(super) fn prepare(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    objects: &DrawObjects,
    targets: &mut HashMap<u64, Target>,
) -> Result<(), Error> {
    // The console's counter is reset before a list is built; one carried across draws runs off
    // its buffer.
    if let Some(gds) = objects.gds {
        // SAFETY: the buffer is the device's GDS, `GDS_BYTES` long, outside any render pass.
        unsafe {
            device.cmd_fill_buffer(buffer, gds, 0, crate::constants::GDS_BYTES, 0);
        }
    }
    for address in &objects.storage_targets {
        let target = targets
            .get_mut(address)
            .ok_or_else(|| Error::Driver(format!("no render target at {address:#x}")))?;
        target.image.attach(buffer, vk::ImageLayout::GENERAL);
        target.fresh = false;
        target.writes += 1;
    }
    Ok(())
}

impl DrawObjects {
    /// The image a dispatch stored to, as the device keeps it; its view keeps its memory alive
    /// while the draw is on the device, even if a later dispatch replaces the image.
    pub(super) fn stored(
        &mut self,
        key: &StoredKey,
        shown: &TextureView,
        stored: &HashMap<u64, Stored>,
    ) -> Result<vk::ImageView, Error> {
        let kept = stored.get(&key.address).filter(|it| it.key.is_read_as(key));
        let kept = kept.ok_or_else(|| {
            Error::Driver(format!("no stored image at {:#x} as {key:?}", key.address))
        })?;
        let mut shown = shown_view(shown, key.format);
        if key.format != kept.key.format {
            // Another format of its family: sampled only (SRGB can't be stored to).
            shown = shown.sampled_only();
        }
        let view = kept.image.sampled_view(shown)?;
        let handle = view.handle;
        self.views.push(view);
        Ok(handle)
    }

    /// The image a draw's pixel program stores to, bound as a storage image: the device made it
    /// for this draw (`objects.build`), and the draw writes it back after it runs.
    pub(super) fn storage_image(
        &mut self,
        spec: &StoredImageSpec,
        stored: &[(StoredKey, &Image)],
        targets: &HashMap<u64, Target>,
    ) -> Result<vk::ImageView, Error> {
        if spec.target {
            return self.stored_target_image(spec, targets);
        }
        let at = spec.stored.address;
        let (_, image) = stored
            .iter()
            .find(|(key, _)| key.address == at)
            .ok_or_else(|| Error::Driver(format!("no storage image at {at:#x}")))?;
        let color = vk::ImageAspectFlags::COLOR;
        let (channels, levels) = (vk::ComponentMapping::default(), (spec.view.levels.0, 1));
        let key = ViewKey::new(
            spec.view.kind,
            spec.key.format,
            channels,
            color,
            levels,
            spec.view.layers,
        );
        let view = image.sampled_view(key)?;
        let handle = view.handle;
        self.views.push(view);
        Ok(handle)
    }

    /// The render target at the store's address, as a storage image: the device's image there
    /// holds what the draw writes, as a dispatch's target store does (`stored_surfaces.rs`).
    /// The draw does not attach it (its pixel program writes no colour), and `record.rs` moves
    /// it to `GENERAL` before the draw.
    fn stored_target_image(
        &mut self,
        spec: &StoredImageSpec,
        targets: &HashMap<u64, Target>,
    ) -> Result<vk::ImageView, Error> {
        let at = spec.stored.address;
        let target = targets
            .get(&at)
            .ok_or_else(|| Error::Driver(format!("no render target at {at:#x}")))?;
        let (format, _) = target_view(&spec.texture, target.spec.format)?;
        let stores = self.context.format_features(format);
        let family = view_family(target.spec.format).contains(&format);
        let made =
            !super::stored::stored_surfaces::storage_usage(&self.context, target.spec.format)
                .is_empty();
        let able = stores.contains(vk::FormatFeatureFlags::STORAGE_IMAGE);
        if !able || !made || !(family || format == target.spec.format) {
            return Err(Error::Unsupported(format!(
                "a draw that stores texels to the render target at {at:#x} as {format:?}, of \
                 format {:?}, which the device can't store to",
                target.spec.format
            )));
        }
        let (channels, color) = (vk::ComponentMapping::default(), vk::ImageAspectFlags::COLOR);
        let level = (spec.texture.base_level, 1);
        let mut key = ViewKey::new(spec.view.kind, format, channels, color, level, (0, 1));
        if format != target.spec.format {
            key.usage = vk::ImageUsageFlags::STORAGE;
        }
        let view = target.image.sampled_view(key)?;
        let handle = view.handle;
        self.views.push(view);
        self.storage_targets.push(at);
        Ok(handle)
    }
}
