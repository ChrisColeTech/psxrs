//! A stage's descriptor set: the buffers, textures and samplers behind each binding, and the
//! writes that join them.

use std::collections::HashMap;

use ash::vk;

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
use crate::services::platform::resources::ViewKey;
use crate::services::renderer::request::{
    Bound, StageRequest, StoredKey, TextureSpec, TextureView,
};
use crate::services::renderer::textures::target_views::target_view;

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
    /// Fills the stage's newly allocated set before recording. Both stage sets were allocated
    /// together by DrawObjects::build; a recorded set is never updated or recycled here.
    pub(super) fn stage_set(
        &mut self,
        stage: &StageRequest,
        set: vk::DescriptorSet,
        targets: &HashMap<u64, Target>,
        held: &mut Held,
    ) -> Result<(), Error> {
        let context = std::sync::Arc::clone(&self.context);
        let device = &context.device;
        let mut writes = Writes::new(stage.bound.len());
        for (binding, bound) in &stage.bound {
            let reading = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
            let image = |view: vk::ImageView| {
                vk::DescriptorImageInfo::default()
                    .image_view(view)
                    .image_layout(reading)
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
                Bound::Texture(texture) => {
                    let view = self.texture(texture, &mut held.textures)?;
                    writes.image(*binding, kind(bound), image(view));
                }
                Bound::Target(address, texture) => {
                    let target = targets.get(address).ok_or_else(|| {
                        Error::Driver(format!("no render target at {address:#x}"))
                    })?;
                    self.sampled_targets.push(*address);
                    let view = self.target((target, texture), &mut held.parts)?;
                    writes.image(*binding, kind(bound), image(view));
                }
                Bound::Stored(key, shown) => {
                    let view = self.stored(key, shown, &held.stored)?;
                    writes.image(*binding, kind(bound), image(view));
                }
                // A null entry is the null descriptor (robustness2's `nullDescriptor`).
                Bound::Textures(entries) => {
                    let mut infos = Vec::with_capacity(entries.len());
                    for entry in entries {
                        let view = match entry {
                            Some(texture) => self.texture(texture, &mut held.textures)?,
                            None => vk::ImageView::null(),
                        };
                        infos.push(image(view));
                    }
                    writes.images(*binding, kind(bound), infos);
                }
                Bound::Sampler(sampler) => {
                    let sampler = held.samplers.get(sampler)?;
                    let info = vk::DescriptorImageInfo::default().sampler(sampler.handle);
                    self.samplers.push(sampler);
                    writes.image(*binding, kind(bound), info);
                }
                Bound::Samplers(entries) => {
                    let mut infos = Vec::with_capacity(entries.len());
                    for entry in entries {
                        let sampler = held.samplers.get(entry)?;
                        infos.push(vk::DescriptorImageInfo::default().sampler(sampler.handle));
                        self.samplers.push(sampler);
                    }
                    writes.images(*binding, kind(bound), infos);
                }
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

    /// The image a dispatch stored to, as the device keeps it. The view keeps its memory alive
    /// while the draw is on the device, even if a later dispatch replaces the image.
    fn stored(
        &mut self,
        key: &StoredKey,
        shown: &TextureView,
        stored: &HashMap<u64, Stored>,
    ) -> Result<vk::ImageView, Error> {
        let kept = stored.get(&key.address).filter(|it| it.key == *key);
        let kept = kept.ok_or_else(|| {
            Error::Driver(format!("no stored image at {:#x} as {key:?}", key.address))
        })?;
        let view = kept.image.sampled_view(shown_view(shown, key.format))?;
        let handle = view.handle;
        self.views.push(view);
        Ok(handle)
    }

    /// A render target as a texture: its own size of it, in the descriptor's number type
    /// (`target_view`), with its channels, and the depth plane alone when it has a stencil plane
    /// too.
    fn target(
        &mut self,
        (target, texture): (&Target, &Texture),
        images: &mut PartImages,
    ) -> Result<vk::ImageView, Error> {
        let (format, channels) = target_view(texture, target.spec.format)?;
        let sampled = vk::FormatFeatureFlags::SAMPLED_IMAGE;
        let other = format != target.spec.format;
        if other && !self.context.format_features(format).contains(sampled) {
            return Err(Error::Unsupported(format!(
                "the render target at {:#x} sampled as {format:?}, which the device can't sample",
                target.spec.address
            )));
        }
        // A target of levels shows the levels the T# names (`Image::is` keeps them inside).
        let levels = match target.spec.levels {
            1 => (0, vk::REMAINING_MIP_LEVELS),
            _ => (
                texture.base_level,
                texture.last_level - texture.base_level + 1,
            ),
        };
        let mut key = ViewKey::new(
            vk::ImageViewType::TYPE_2D,
            format,
            channels,
            target.image.aspect & !vk::ImageAspectFlags::STENCIL,
            levels,
            (0, vk::REMAINING_ARRAY_LAYERS),
        );
        if other {
            key = key.sampled_only();
        }
        let view = self
            .shown_part(target, texture, format, images)?
            .sampled_view(key)?;
        let handle = view.handle;
        self.views.push(view);
        Ok(handle)
    }
}
