//! The images a dispatch binds (`Compute::run_images`). One device image may be bound at
//! several bindings (a level it samples, another it stores to). A sampled binding is read
//! through a sampled-image descriptor, with no sampler (a fetch) or with one; a stored one
//! through a storage-image descriptor, whose view is one level with the image's own format
//! and no channel selects (a storage view may not have any). Texels to copy in go first, every
//! level; an image with a stored binding is in the general layout for the dispatch, and is
//! left ready to be sampled, after a barrier, since later draws read it (`render/stored.rs`).

use std::sync::Arc;

use ash::vk;

use super::context::Context;
use super::resources::{HostBuffer, Image};
use crate::model::Error;

/// One device image as a dispatch binds it, at one binding or more.
pub(crate) struct BoundImage<'a> {
    pub(super) image: &'a mut Image,
    /// Some binding stores to it.
    pub(super) stored: bool,
    /// Texels to copy in before the dispatch, and where each level's are.
    pub(super) upload: Option<(HostBuffer, Vec<vk::BufferImageCopy>)>,
    /// Each binding's view, and whether that binding stores.
    pub(super) views: Vec<(u32, vk::ImageView, bool)>,
}

fn descriptor(stores: bool) -> vk::DescriptorType {
    match stores {
        true => vk::DescriptorType::STORAGE_IMAGE,
        false => vk::DescriptorType::SAMPLED_IMAGE,
    }
}

impl BoundImage<'_> {
    /// Each binding and its descriptor type.
    pub(super) fn kinds(&self) -> impl Iterator<Item = (u32, vk::DescriptorType)> + '_ {
        let views = self.views.iter();
        views.map(|(binding, _, stores)| (*binding, descriptor(*stores)))
    }

    fn layout(&self) -> vk::ImageLayout {
        match self.stored {
            true => vk::ImageLayout::GENERAL,
            false => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        }
    }

    /// Points the set's bindings at the image's views.
    pub(super) fn write(&self, device: &ash::Device, set: vk::DescriptorSet) {
        for &(binding, view, stores) in &self.views {
            let info = [vk::DescriptorImageInfo::default()
                .image_view(view)
                .image_layout(self.layout())];
            let write = [vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(binding)
                .descriptor_type(descriptor(stores))
                .image_info(&info)];
            // SAFETY: the set and the view are live, and no submitted work uses the set.
            unsafe { device.update_descriptor_sets(&write, &[]) };
        }
    }

    /// Records the copy of its texels, then the layout the dispatch uses, after everything
    /// before it.
    pub(super) fn before(&mut self, device: &ash::Device, command: vk::CommandBuffer) {
        if let Some((upload, regions)) = &self.upload {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            self.image.attach(command, writing);
            // SAFETY: the image is in the transfer layout, and the buffer holds each region's
            // texels as tight rows (`staged`); both live until the device is done.
            unsafe {
                let (buffer, image) = (upload.buffer, self.image.image);
                device.cmd_copy_buffer_to_image(command, buffer, image, writing, regions);
            }
        }
        self.image.attach(command, self.layout());
    }

    /// An image a dispatch stored to is sampled by later draws.
    pub(super) fn after(&mut self, command: vk::CommandBuffer) {
        if self.stored {
            self.image
                .attach(command, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
        }
    }
}

/// A staging buffer holding `texels`.
pub(super) fn staged(context: &Arc<Context>, texels: &[u8]) -> Result<HostBuffer, Error> {
    let usage = vk::BufferUsageFlags::TRANSFER_SRC;
    let mut buffer = HostBuffer::create(context, texels.len() as u64, usage)?;
    buffer.bytes_mut()[..texels.len()].copy_from_slice(texels);
    Ok(buffer)
}
