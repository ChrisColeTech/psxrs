//! Reading back an image a dispatch stored to, when its guest memory is used again: the
//! device's texels go to the memory, which then holds what was stored, and the device lets the
//! image go (draws then read the memory, as any texture's).

use ash::vk;

use super::super::RenderDevice;
use crate::model::Error;
use crate::services::platform::resources::{HostBuffer, layers};

impl RenderDevice {
    /// The texels of the image kept at `address`, as tight rows, slice after slice, of
    /// `texel` bytes each; the device keeps the image no longer. `None` when it keeps none
    /// there.
    pub fn take_stored(&mut self, address: u64, texel: u64) -> Result<Option<Vec<u8>>, Error> {
        let Some(mut stored) = self.held.stored.remove(&address) else {
            return Ok(None);
        };
        let extent = stored.key.extent;
        let texels = [extent.width, extent.height, extent.depth].map(u64::from);
        let bytes = texels.iter().product::<u64>() * texel;
        let staging = HostBuffer::read_back(&self.context, bytes)?;
        let (device, image) = (self.context.device.clone(), &mut stored.image);
        let color = vk::ImageAspectFlags::COLOR;
        self.commands.run(None, None, |buffer| {
            let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            image.attach(buffer, reading);
            let region = [vk::BufferImageCopy::default()
                .image_subresource(layers(color))
                .image_extent(extent)];
            // SAFETY: the image is in the transfer layout after everything before it, the
            // region is all of it, and the buffer holds that many texels of `texel` bytes.
            unsafe {
                device.cmd_copy_image_to_buffer(
                    buffer,
                    image.image,
                    reading,
                    staging.buffer,
                    &region,
                )
            };
            Ok(())
        })?;
        Ok(Some(staging.bytes()[..bytes as usize].to_vec()))
    }
}
