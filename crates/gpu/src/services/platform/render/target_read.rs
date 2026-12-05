//! Reading a colour target's texels back: the top left of one that is shown, or all of one
//! whose guest memory is used again, which the device then lets go
//! (`renderer/gfx10/target_back.rs`).

use ash::vk;

use super::super::RenderDevice;
use super::Target;
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::platform::resources::{HostBuffer, four_byte_texels, layers, read_back_bytes};

/// How many bytes a read-back of `extent` texels takes. Its readers expect four bytes a
/// texel, so any other format is refused by name: its copy would go past the buffer's end.
fn read_bytes(format: vk::Format, extent: vk::Extent2D) -> Result<u64, Error> {
    if !four_byte_texels(format) {
        let reason = format!("reading back a target of format {format:?}");
        return Err(Error::Unsupported(reason));
    }
    Ok(u64::from(extent.width) * u64::from(extent.height) * 4)
}

impl RenderDevice {
    /// The top-left `width` x `height` texels of the colour target at `address`, as tight rows
    /// of its own bytes; `None` when nothing was rendered there. Its readers expect four bytes
    /// a texel, so any other format is refused by name.
    pub fn read_target(
        &mut self,
        address: u64,
        width: u32,
        height: u32,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.finish(Flush::TargetShown)?;
        let Some(target) = self.targets.get_mut(&address) else {
            return Ok(None);
        };
        if target.image.aspect != vk::ImageAspectFlags::COLOR || target.fresh {
            return Ok(None);
        }
        let extent = vk::Extent2D {
            width: width.min(target.spec.width),
            height: height.min(target.spec.height),
        };
        read_bytes(target.spec.format, extent)?;
        let texels = copy_out(self, address, extent, 4)?;
        Ok(Some(texels))
    }

    /// Every texel of the colour target at `address`, as tight rows of its own bytes (four, or
    /// one for a one-channel target); the device keeps the target no longer, and a later draw
    /// there starts a new one. `None` when it keeps no colour target there.
    pub fn take_target(&mut self, address: u64) -> Result<Option<Vec<u8>>, Error> {
        self.finish(Flush::TargetShown)?;
        let Some(target) = self.targets.get(&address) else {
            return Ok(None);
        };
        if target.image.aspect != vk::ImageAspectFlags::COLOR {
            return Ok(None);
        }
        let format = target.spec.format;
        let Some(texel) = read_back_bytes(format) else {
            let reason = format!("putting a target of format {format:?} in memory");
            return Err(Error::Unsupported(reason));
        };
        let extent = vk::Extent2D {
            width: target.spec.width,
            height: target.spec.height,
        };
        let texels = copy_out(self, address, extent, texel)?;
        self.targets.remove(&address);
        Ok(Some(texels))
    }
}

/// The top-left `extent` of the colour target at `address`, `texel` bytes a texel.
fn copy_out(
    device: &mut RenderDevice,
    address: u64,
    extent: vk::Extent2D,
    texel: u64,
) -> Result<Vec<u8>, Error> {
    let missing = || Error::Driver(format!("the device keeps no target at {address:#x}"));
    let target: &mut Target = device.targets.get_mut(&address).ok_or_else(missing)?;
    let bytes = u64::from(extent.width) * u64::from(extent.height) * texel;
    let staging = HostBuffer::read_back(&device.context, bytes)?;
    let (vulkan, image) = (device.context.device.clone(), &mut target.image);
    device.commands.run(None, None, |buffer| {
        let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        image.transition(buffer, reading);
        let region = [vk::BufferImageCopy::default()
            .image_subresource(layers(vk::ImageAspectFlags::COLOR))
            .image_extent(extent.into())];
        // SAFETY: the image is in the transfer layout, the region is inside it, and the
        // staging buffer holds its texels, `texel` bytes each, the format's own size.
        unsafe {
            vulkan.cmd_copy_image_to_buffer(buffer, image.image, reading, staging.buffer, &region)
        };
        Ok(())
    })?;
    Ok(staging.bytes()[..bytes as usize].to_vec())
}

#[cfg(test)]
#[path = "tests/targets.rs"]
mod tests;
