//! A stage's descriptor set: the buffers, textures and samplers behind each binding, and the
//! writes that join them.

use super::descriptor_writes::Writes;
use super::key_parts::kind;
use super::objects::DrawObjects;
use super::parts::PartImages;
use super::textures::Textures;
use super::{Held, Target};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Image, ViewKey};
use crate::services::renderer::request::{
    Bound, StageRequest, StoredKey, StreamBytes, TextureSpec, TextureView,
};
use crate::services::renderer::textures::target_views::target_view;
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
                Bound::Storage(StreamBytes::Kept(bytes)) => {
                    // The device's own copy, as kept streams' (`stream_buffers.rs`, R5b).
                    let piece = held.streams.bind(bytes)?;
                    let part = vk::DescriptorBufferInfo::default().buffer(piece.block.buffer);
                    let part = part.offset(piece.offset).range(bytes.len().max(1) as u64);
                    self.kept_streams.push(piece);
                    writes.buffer(*binding, kind(bound), part);
                }
                Bound::Storage(_) | Bound::Words(_) => {
                    let place = held.memory.put(bound.buffer_bytes().unwrap_or_default())?;
                    let part = vk::DescriptorBufferInfo::default()
                        .buffer(place.buffer)
                        .offset(place.offset)
                        .range(place.size);
                    writes.buffer(*binding, kind(bound), part);
                }
                Bound::Guest(range) => {
                    let (part, chunk) = held.guest_buffer(&context, range)?;
                    self.guest_chunks.push(chunk);
                    self.stored.extend(range.stored.map(|at| (at, range.bytes)));
                    writes.buffer(*binding, kind(bound), part);
                }
                Bound::Gds(buffer) => {
                    // The one GDS the interpreter made for both draws and dispatches, kept
                    // alive by `DispatchState`, not by this recording slot.
                    let part = vk::DescriptorBufferInfo::default()
                        .buffer(*buffer)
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

    /// A render target as a texture: its own size of it, its channels, the depth plane alone when
    /// it has a stencil plane; and the layout it is sampled in (a part's copy is shader-read).
    fn target(
        &mut self,
        (target, texture): (&Target, &Texture),
        images: &mut PartImages,
    ) -> Result<(vk::ImageView, vk::ImageLayout), Error> {
        let (key, format) = target_key(&self.context, target, texture)?;
        let own_depth = self.read_depth == Some(target.spec.address);
        // A depth target the draw attaches may not be sampled itself: it is copied instead
        // (`parts.rs`, docs/waves/M7.md §23). A kept table's element is left as it is: that is
        // the feedback-loop layout.
        let copy = (own_depth && !target.in_table)
            || crate::services::renderer::draw_trace::copy_targets();
        let shown = self.shown_part(target, texture, format, images, copy)?;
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
/// channels and the levels it names, the depth plane alone with a stencil plane, or that plane
/// for a T# at its address (`stencil_views.rs`); its format.
pub(super) fn target_key(
    context: &Context,
    target: &Target,
    texture: &Texture,
) -> Result<(ViewKey, vk::Format), Error> {
    let (format, channels) = target_view(texture, target.spec.format)?;
    let (sampled, at) = (vk::FormatFeatureFlags::SAMPLED_IMAGE, target.spec.address);
    let other = format != target.spec.format;
    if other && !context.format_features(format).contains(sampled) {
        return Err(Error::Unsupported(format!(
            "the render target at {at:#x} sampled as {format:?}, which the device can't sample"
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
    let aspect = super::stencil_views::shown_aspect(target.image.aspect, at, texture)?;
    let mut key = ViewKey::new(kind, format, channels, aspect, levels, layers);
    if other {
        key = key.sampled_only();
    }
    Ok((key, format))
}
