//! A stage's descriptor set: its layout from what the stage binds, the buffers, textures and
//! samplers behind each binding, and the writes that join them.

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use super::textures::Textures;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::vk_error;
use crate::services::platform::resources::range;
use crate::services::renderer::request::{Bound, SamplerSpec, StageRequest, TextureSpec};
use crate::services::renderer::textures::target_channels;

fn kind(bound: &Bound) -> vk::DescriptorType {
    match bound {
        Bound::Storage(_) => vk::DescriptorType::STORAGE_BUFFER,
        Bound::Words(_) => vk::DescriptorType::UNIFORM_BUFFER,
        Bound::Texture(_) | Bound::Target(..) => vk::DescriptorType::SAMPLED_IMAGE,
        Bound::Sampler(_) => vk::DescriptorType::SAMPLER,
    }
}

impl DrawObjects {
    /// Adds the stage's set layout and set, in stage order (vertex is set 0, pixel set 1).
    pub(super) fn stage_set(
        &mut self,
        stage: &StageRequest,
        flags: vk::ShaderStageFlags,
        targets: &HashMap<u64, Target>,
        textures: &mut Textures,
    ) -> Result<(), Error> {
        let context = std::sync::Arc::clone(&self.context);
        let device = &context.device;
        let bindings: Vec<_> = stage
            .bound
            .iter()
            .map(|(binding, bound)| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(*binding)
                    .descriptor_type(kind(bound))
                    .descriptor_count(1)
                    .stage_flags(flags)
            })
            .collect();
        let layout_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
        // SAFETY: layout_info points at the live bindings; the layout is released in Drop.
        let layout = unsafe { device.create_descriptor_set_layout(&layout_info, None) }
            .map_err(|error| vk_error("descriptor-set layout creation", error))?;
        self.set_layouts.push(layout);
        let layouts = [layout];
        let allocation = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.pool)
            .set_layouts(&layouts);
        // SAFETY: the pool and layout are live and belong to this device.
        let set = unsafe { device.allocate_descriptor_sets(&allocation) }
            .map_err(|error| vk_error("descriptor-set allocation", error))?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Driver("no descriptor set was allocated".into()))?;
        self.sets.push(set);
        for (binding, bound) in &stage.bound {
            let write = vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(*binding)
                .descriptor_type(kind(bound));
            let reading = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
            let image = |view: vk::ImageView| {
                [vk::DescriptorImageInfo::default()
                    .image_view(view)
                    .image_layout(reading)]
            };
            let (buffers, images) = match bound {
                Bound::Storage(bytes) | Bound::Words(bytes) => {
                    let usage =
                        vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::UNIFORM_BUFFER;
                    let buffer = self.keep_buffer(bytes, usage)?;
                    let whole = vk::DescriptorBufferInfo::default()
                        .buffer(buffer)
                        .range(vk::WHOLE_SIZE);
                    (vec![whole], Vec::new())
                }
                Bound::Texture(texture) => {
                    let view = self.texture(texture, textures)?;
                    (Vec::new(), image(view).to_vec())
                }
                Bound::Target(address, texture) => {
                    let target = targets.get(address).ok_or_else(|| {
                        Error::Driver(format!("no render target at {address:#x}"))
                    })?;
                    self.sampled_targets.push(*address);
                    let view = self.target(target, texture)?;
                    (Vec::new(), image(view).to_vec())
                }
                Bound::Sampler(sampler) => {
                    let sampler = self.sampler(sampler)?;
                    let info = vk::DescriptorImageInfo::default().sampler(sampler);
                    (Vec::new(), vec![info])
                }
            };
            let write = if buffers.is_empty() {
                write.image_info(&images)
            } else {
                write.buffer_info(&buffers)
            };
            // SAFETY: the set and everything the infos name are live; the info arrays outlive
            // the call.
            unsafe { device.update_descriptor_sets(&[write], &[]) };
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
        let ((level, levels), (layer, layers)) = (texture.view.levels, texture.view.layers);
        let shown = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(level)
            .level_count(levels)
            .base_array_layer(layer)
            .layer_count(layers);
        let info = vk::ImageViewCreateInfo::default()
            .image(image.image)
            .view_type(texture.view.kind)
            .format(texture.key.format)
            .components(texture.view.channels)
            .subresource_range(shown);
        self.textures.push(image);
        self.view(&info)
    }

    /// A render target as a texture: its own size of it, with the descriptor's channels, and
    /// the depth plane alone when it has a stencil plane too.
    fn target(&mut self, target: &Target, texture: &Texture) -> Result<vk::ImageView, Error> {
        let format = target.spec.format;
        let info = vk::ImageViewCreateInfo::default()
            .image(self.shown_part(target, texture)?)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .components(target_channels(texture, format)?)
            .subresource_range(range(target.image.aspect & !vk::ImageAspectFlags::STENCIL));
        self.view(&info)
    }

    fn view(&mut self, info: &vk::ImageViewCreateInfo) -> Result<vk::ImageView, Error> {
        // SAFETY: the image is live and bound to memory, and the callers name its format and
        // subresources it has; the view is released in Drop, before the image.
        let view = unsafe { self.context.device.create_image_view(info, None) }
            .map_err(|error| vk_error("texture-view creation", error))?;
        self.views.push(view);
        Ok(view)
    }

    fn sampler(&mut self, sampler: &SamplerSpec) -> Result<vk::Sampler, Error> {
        let greatest = self.context.max_anisotropy;
        let anisotropy = sampler.anisotropy.zip(greatest);
        let info = vk::SamplerCreateInfo::default()
            .anisotropy_enable(anisotropy.is_some())
            .max_anisotropy(anisotropy.map_or(1.0, |(wanted, greatest)| wanted.min(greatest)))
            .mag_filter(sampler.magnify)
            .min_filter(sampler.minify)
            .mipmap_mode(sampler.mip)
            .address_mode_u(sampler.address[0])
            .address_mode_v(sampler.address[1])
            .address_mode_w(sampler.address[2])
            .min_lod(sampler.levels[0])
            .max_lod(sampler.levels[1])
            .mip_lod_bias(sampler.bias);
        // SAFETY: info has no pointers; the sampler is released in Drop.
        let created = unsafe { self.context.device.create_sampler(&info, None) }
            .map_err(|error| vk_error("sampler creation", error))?;
        self.samplers.push(created);
        Ok(created)
    }
}
