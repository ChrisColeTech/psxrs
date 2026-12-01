//! A stage's descriptor set: its layout from what the stage binds, the buffers, textures and
//! samplers behind each binding, and the writes that join them.

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::objects::{DrawObjects, Upload};
use crate::model::Error;
use crate::services::platform::context::vk_error;
use crate::services::platform::resources::{HostBuffer, Image, range};
use crate::services::renderer::request::{Bound, SamplerSpec, StageRequest, TextureSpec};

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
                Bound::Texture(texture) => (Vec::new(), image(self.upload(texture)?).to_vec()),
                Bound::Target(address, texture) => {
                    let target = targets.get(address).ok_or_else(|| {
                        Error::Driver(format!("no render target at {address:#x}"))
                    })?;
                    self.sampled_targets.push(*address);
                    let view = self.shown_part(target, texture)?;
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

    /// The texture's image (filled when the draw is recorded) and a view with its channels.
    fn upload(&mut self, texture: &TextureSpec) -> Result<vk::ImageView, Error> {
        let extent = vk::Extent2D {
            width: texture.width,
            height: texture.height,
        };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        let color = vk::ImageAspectFlags::COLOR;
        let image = Image::create(&self.context, texture.format, extent, usage, color)?;
        let source = vk::BufferUsageFlags::TRANSFER_SRC;
        let size = texture.bytes.len() as u64;
        let mut staging = HostBuffer::create(&self.context, size, source)?;
        staging.bytes_mut()[..texture.bytes.len()].copy_from_slice(&texture.bytes);
        let info = vk::ImageViewCreateInfo::default()
            .image(image.image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(texture.format)
            .components(texture.channels)
            .subresource_range(range(color));
        // SAFETY: the image is bound to memory and the view matches its format and its one
        // subresource; the view is released in Drop, before the image.
        let view = unsafe { self.context.device.create_image_view(&info, None) }
            .map_err(|error| vk_error("texture-view creation", error))?;
        self.views.push(view);
        self.uploads.push(Upload {
            image,
            staging,
            pitch: texture.pitch,
        });
        Ok(view)
    }

    fn sampler(&mut self, sampler: &SamplerSpec) -> Result<vk::Sampler, Error> {
        let info = vk::SamplerCreateInfo::default()
            .mag_filter(sampler.magnify)
            .min_filter(sampler.minify)
            .mipmap_mode(sampler.mip)
            .address_mode_u(sampler.address[0])
            .address_mode_v(sampler.address[1])
            .address_mode_w(sampler.address[2])
            .max_lod(vk::LOD_CLAMP_NONE);
        // SAFETY: info has no pointers; the sampler is released in Drop.
        let created = unsafe { self.context.device.create_sampler(&info, None) }
            .map_err(|error| vk_error("sampler creation", error))?;
        self.samplers.push(created);
        Ok(created)
    }
}
