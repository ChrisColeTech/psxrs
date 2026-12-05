//! The images a dispatch binds (`Compute::run_images`). A sampled one is read through a
//! sampled-image descriptor, with no sampler (a fetch); a stored one through a storage-image
//! descriptor, whose view has the image's own format and no channel selects (a storage view
//! may not have any). Texels to copy in go first; a stored image is left ready to be sampled,
//! after a barrier, since later draws read it (`render/stored.rs`).

use std::sync::Arc;

use ash::vk;

use super::context::Context;
use super::resources::{HostBuffer, Image, layers};
use crate::model::Error;

/// One image as a dispatch binds it.
pub(crate) struct BoundImage<'a> {
    pub(super) binding: u32,
    pub(super) image: &'a mut Image,
    pub(super) view: vk::ImageView,
    pub(super) extent: vk::Extent3D,
    pub(super) stored: bool,
    /// Texels to copy in before the dispatch, as tight rows.
    pub(super) upload: Option<HostBuffer>,
}

impl BoundImage<'_> {
    pub(super) fn descriptor(&self) -> vk::DescriptorType {
        match self.stored {
            true => vk::DescriptorType::STORAGE_IMAGE,
            false => vk::DescriptorType::SAMPLED_IMAGE,
        }
    }

    fn layout(&self) -> vk::ImageLayout {
        match self.stored {
            true => vk::ImageLayout::GENERAL,
            false => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        }
    }

    /// Points the set's binding at the image.
    pub(super) fn write(&self, device: &ash::Device, set: vk::DescriptorSet) {
        let info = [vk::DescriptorImageInfo::default()
            .image_view(self.view)
            .image_layout(self.layout())];
        let write = [vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(self.binding)
            .descriptor_type(self.descriptor())
            .image_info(&info)];
        // SAFETY: the set and the view are live, and no submitted work uses the set.
        unsafe { device.update_descriptor_sets(&write, &[]) };
    }

    /// Records the copy of its texels, then the layout the dispatch uses, after everything
    /// before it.
    pub(super) fn before(&mut self, device: &ash::Device, command: vk::CommandBuffer) {
        if let Some(upload) = &self.upload {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            self.image.attach(command, writing);
            let region = [vk::BufferImageCopy::default()
                .image_subresource(layers(self.image.aspect))
                .image_extent(self.extent)];
            // SAFETY: the image is in the transfer layout, and the buffer holds its texels as
            // tight rows (`staged`); both live until the device is done.
            unsafe {
                let (buffer, image) = (upload.buffer, self.image.image);
                device.cmd_copy_buffer_to_image(command, buffer, image, writing, &region);
            }
        }
        self.image.attach(command, self.layout());
    }

    /// A stored image is sampled by later draws.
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
