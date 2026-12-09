//! Reading back an image a dispatch stored to, when its guest memory is used again: the
//! device's texels go to the memory, which then holds what was stored, and the device lets the
//! image go (draws then read the memory, as any texture's). A draw's own storage image is read
//! back the same way as soon as it has run (`record_stored`).

use ash::vk;

use super::super::RenderDevice;
use super::stored_parts::{level_extent, level_layers};
use crate::model::Error;
use crate::services::platform::resources::{HostBuffer, Image};
use crate::services::renderer::request::StoredKey;

impl RenderDevice {
    /// Every level's texels of the image kept at `address`, as tight rows, slice after slice
    /// (layers, or a volume's depth), of `texel` bytes each; the device keeps the image no
    /// longer. `None` when it keeps none there.
    pub fn take_stored(&mut self, address: u64, texel: u64) -> Result<Option<Vec<Vec<u8>>>, Error> {
        let Some(mut stored) = self.held.stored.remove(&address) else {
            return Ok(None);
        };
        let key = stored.key;
        read_levels(self, &mut stored.image, &key, texel).map(Some)
    }
}

/// Every level's texels of `image`, as `take_stored` reads a kept one: the caller owns it and
/// has run what wrote it.
pub(in crate::services::platform::render) fn read_levels(
    device: &mut RenderDevice,
    image: &mut Image,
    key: &StoredKey,
    texel: u64,
) -> Result<Vec<Vec<u8>>, Error> {
    let (mut places, mut regions, mut bytes) = (Vec::new(), Vec::new(), 0);
    for level in 0..key.levels {
        let extent = level_extent(key, level);
        let texels = [extent.width, extent.height, extent.depth].map(u64::from);
        let size = texels.iter().product::<u64>() * u64::from(key.layers) * texel;
        regions.push(
            vk::BufferImageCopy::default()
                .buffer_offset(bytes)
                .image_subresource(level_layers(key, level))
                .image_extent(extent),
        );
        places.push((bytes, size));
        bytes = (bytes + size).next_multiple_of(16);
    }
    let staging = HostBuffer::read_back(&device.context, bytes.max(4))?;
    let (context, image) = (device.context.clone(), image);
    device.commands.run(None, None, |buffer| {
        let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        image.attach(buffer, reading);
        // SAFETY: the image is in the transfer layout after everything before it, each region
        // is a whole level, and the buffer holds them all, `texel` bytes a texel.
        unsafe {
            context.device.cmd_copy_image_to_buffer(
                buffer,
                image.image,
                reading,
                staging.buffer,
                &regions,
            )
        };
        Ok(())
    })?;
    let all = staging.bytes();
    Ok(places
        .iter()
        .map(|&(at, size)| all[at as usize..][..size as usize].to_vec())
        .collect())
}
