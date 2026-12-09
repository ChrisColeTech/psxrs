//! A stage's descriptor set: the buffers, textures and samplers behind each binding, and the
//! writes that join them.

use super::descriptor_writes::Writes;
use super::key_parts::kind;
use super::objects::DrawObjects;
use super::parts::PartImages;
use super::stored::Stored;
use super::textures::Textures;
use super::{Held, Target};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Image, ViewKey};
use crate::services::renderer::request::{
    Bound, StageRequest, StoredImageSpec, StoredKey, TextureSpec, TextureView,
};
use crate::services::renderer::textures::target_views::{target_view, view_family};
use ash::vk;
use std::collections::HashMap;

/// The colour view a descriptor shows, of an image of `format`.
pub(super) fn shown_view(view: &TextureView, format: vk::Format) -> ViewKey {
    let color = vk::ImageAspectFlags::COLOR;
    ViewKey::new(
        view.kind,
        format,
        view.channels,
        color,
        view.levels,
        view.layers,
    )
}

impl DrawObjects {
    /// Fills the stage's newly allocated set before recording (both sets allocated together by
    /// DrawObjects::build; a recorded set is never updated or recycled here).
    pub(super) fn stage_set(
        &mut self,
        stage: &StageRequest,
        set: vk::DescriptorSet,
        targets: &HashMap<u64, Target>,
        held: &mut Held,
        stored: &[(StoredKey, &Image)],
    ) -> Result<(), Error> {
        let context = std::sync::Arc::clone(&self.context);
        let device = &context.device;
        let mut writes = Writes::new(stage.bound.len());
        for (binding, bound) in &stage.bound {
            let reading = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
            let image = |view: vk::ImageView| {
                let info = vk::DescriptorImageInfo::default().image_view(view);
                info.image_layout(reading)
            };
            match bound {
                Bound::Storage(bytes) | Bound::Words(bytes) => {
                    let place = held.memory.put(bytes)?;
                    let part = vk::DescriptorBufferInfo::default()
                        .buffer(place.buffer)
                        .offset(place.offset)
                        .range(place.size);
                    writes.buffer(*binding, kind(bound), part);
                }
                Bound::Guest(base, offset, bytes) => {
                    let part = held.guest_buffer(&context, (*base, *offset, *bytes))?;
                    writes.buffer(*binding, kind(bound), part);
                }
                Bound::Gds => {
                    let buffer = held.gds_buffer(&context)?;
                    self.gds = Some(buffer);
                    let part = vk::DescriptorBufferInfo::default()
                        .buffer(buffer)
                        .offset(0)
                        .range(crate::constants::GDS_BYTES);
                    writes.buffer(*binding, kind(bound), part);
                }
                Bound::Texture(texture) => {
                    let view = self.texture(texture, &mut held.textures)?;
                    writes.image(*binding, kind(bound), image(view));
                }
                Bound::Target(address, texture) => {
                    let target = targets
                        .get(address)
                        .ok_or_else(|| Error::Driver(format!("no target at {address:#x}")))?;
                    self.sampled_targets.push(*address);
                    let (view, layout) = self.target((target, texture), &mut held.parts)?;
                    writes.image(*binding, kind(bound), image(view).image_layout(layout));
                }
                Bound::Stored(key, shown) => {
                    let view = self.stored(key, shown, &held.stored)?;
                    writes.image(*binding, kind(bound), image(view));
                }
                Bound::StorageImage(spec) => {
                    let view = self.storage_image(spec, stored, targets)?;
                    let info = image(view).image_layout(vk::ImageLayout::GENERAL);
                    writes.image(*binding, kind(bound), info);
                }
                Bound::Sampler(sampler) => {
                    let sampler = held.samplers.get(sampler)?;
                    let info = vk::DescriptorImageInfo::default().sampler(sampler.handle);
                    self.samplers.push(sampler);
                    writes.image(*binding, kind(bound), info);
                }
                // In a set of its own, written before the draw (`tables.rs`).
                Bound::Table(_) => {}
            }
        }
        if writes.apply(set, |writes| {
            // SAFETY: owning infos are sealed before pointer construction; this draw retains
            // all referenced objects. No set has yet been recorded or submitted.
            unsafe { device.update_descriptor_sets(writes, &[]) };
        }) {
            held.descriptor_updates += 1;
        }
        Ok(())
    }

    /// The part of the texture's image its descriptor shows.
    fn texture(
        &mut self,
        texture: &TextureSpec,
        textures: &mut Textures,
    ) -> Result<vk::ImageView, Error> {
        let image = timed(Phase::Textures, || textures.image(texture))?;
        let view = image.sampled_view(shown_view(&texture.view, texture.key.format))?;
        let handle = view.handle;
        self.views.push(view);
        self.textures.push(image);
        Ok(handle)
    }

    /// The image a draw's pixel program stores to, bound as a storage image: the device made it
    /// for this draw (`objects.build`), and the draw writes it back after it runs. Its view is
    /// the T#'s first level, with no channel selects (`platform/render/draw_store.rs`).
    fn storage_image(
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

    /// The image a dispatch stored to, as the device keeps it; its view keeps its memory alive
    /// while the draw is on the device, even if a later dispatch replaces the image.
    fn stored(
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

    /// A render target as a texture: its own size of it, its channels, the depth plane alone when
    /// it has a stencil plane; and the layout it is sampled in (a part's copy is shader-read).
    fn target(
        &mut self,
        (target, texture): (&Target, &Texture),
        images: &mut PartImages,
    ) -> Result<(vk::ImageView, vk::ImageLayout), Error> {
        let (key, format) = target_key(&self.context, target, texture)?;
        let own_depth = self.read_depth == Some(target.spec.address);
        let shown = self.shown_part(target, texture, format, images)?;
        let layout = match std::ptr::eq(shown, &target.image) {
            true => target.sampled_by(own_depth),
            false => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        };
        let view = shown.sampled_view(key)?;
        let handle = view.handle;
        self.views.push(view);
        Ok((handle, layout))
    }
}

/// The view of a render target a T# that is it shows (`DrawObjects::target`, kept tables): its
/// channels and the levels it names, the depth plane alone with a stencil plane; its format.
pub(super) fn target_key(
    context: &Context,
    target: &Target,
    texture: &Texture,
) -> Result<(ViewKey, vk::Format), Error> {
    let (format, channels) = target_view(texture, target.spec.format)?;
    let sampled = vk::FormatFeatureFlags::SAMPLED_IMAGE;
    let other = format != target.spec.format;
    if other && !context.format_features(format).contains(sampled) {
        return Err(Error::Unsupported(format!(
            "the render target at {:#x} sampled as {format:?}, which the device can't sample",
            target.spec.address
        )));
    }
    // A target of levels shows the levels the T# names (`Image::is` keeps them inside), and an
    // array target the layers it has (`parts::array_view`).
    let levels = match target.spec.levels {
        1 => (0, vk::REMAINING_MIP_LEVELS),
        _ => (
            texture.base_level,
            texture.last_level - texture.base_level + 1,
        ),
    };
    let (kind, layers) = super::parts::array_view(target, texture);
    let mut key = ViewKey::new(
        kind,
        format,
        channels,
        target.image.aspect & !vk::ImageAspectFlags::STENCIL,
        levels,
        layers,
    );
    if other {
        key = key.sampled_only();
    }
    Ok((key, format))
}
