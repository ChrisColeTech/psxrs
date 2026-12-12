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
        let texels = copy_out(self, address, &[extent], (vk::ImageAspectFlags::COLOR, 4))?;
        Ok(Some(texels))
    }

    /// A developer's frame dump: level 0 of the four-half-float colour target at `address`, as
    /// tight rows of its own eight bytes a texel; `None` for another format or none there.
    pub fn read_halves(&mut self, address: u64) -> Result<Option<Vec<u8>>, Error> {
        self.finish(Flush::TargetShown)?;
        let Some(target) = self.targets.get(&address) else {
            return Ok(None);
        };
        if target.spec.format != vk::Format::R16G16B16A16_SFLOAT || target.fresh {
            return Ok(None);
        }
        let extent = vk::Extent2D {
            width: target.spec.width,
            height: target.spec.height,
        };
        let color = (vk::ImageAspectFlags::COLOR, 8);
        Ok(Some(copy_out(self, address, &[extent], color)?))
    }

    /// Every texel of the colour target at `address`, every level, level 0 first, as tight
    /// rows of its own bytes (four, or one for a one-channel target); the device keeps the
    /// target no longer, and a later draw there starts a new one. `None` when it keeps no
    /// colour target there.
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
        let side = |size: u32, level: u32| (size >> level).max(1);
        let extents: Vec<vk::Extent2D> = (0..target.spec.levels)
            .map(|level| vk::Extent2D {
                width: side(target.spec.width, level),
                height: side(target.spec.height, level),
            })
            .collect();
        let texels = copy_out(
            self,
            address,
            &extents,
            (vk::ImageAspectFlags::COLOR, texel),
        )?;
        self.targets.remove(&address);
        Ok(Some(texels))
    }

    /// Every texel of the stencil plane of the depth target at `address`, every level, level 0
    /// first, a byte a texel as tight rows; the target stays. `None` when the device keeps no
    /// depth target with a stencil plane there.
    pub fn read_stencil(&mut self, address: u64) -> Result<Option<Vec<u8>>, Error> {
        self.finish(Flush::TargetShown)?;
        let Some(target) = self.targets.get(&address) else {
            return Ok(None);
        };
        if !target.image.aspect.contains(vk::ImageAspectFlags::STENCIL) {
            return Ok(None);
        }
        let side = |size: u32, level: u32| (size >> level).max(1);
        let extents: Vec<vk::Extent2D> = (0..target.spec.levels)
            .map(|level| vk::Extent2D {
                width: side(target.spec.width, level),
                height: side(target.spec.height, level),
            })
            .collect();
        let stencil = (vk::ImageAspectFlags::STENCIL, 1);
        Ok(Some(copy_out(self, address, &extents, stencil)?))
    }
}

/// The top-left `extents[level]` of each level of the target at `address`, one after the
/// other, `texel` bytes a texel of the `aspect`.
pub(in crate::services::platform::render) fn copy_out(
    device: &mut RenderDevice,
    address: u64,
    extents: &[vk::Extent2D],
    read: (vk::ImageAspectFlags, u64),
) -> Result<Vec<u8>, Error> {
    copy_layers(device, address, extents, read, 1)
}

/// `copy_out` of the target's first `count` layers: each level's layers one after the other.
pub(in crate::services::platform::render) fn copy_layers(
    device: &mut RenderDevice,
    address: u64,
    extents: &[vk::Extent2D],
    (aspect, texel): (vk::ImageAspectFlags, u64),
    count: u32,
) -> Result<Vec<u8>, Error> {
    let missing = || Error::Driver(format!("the device keeps no target at {address:#x}"));
    let target: &mut Target = device.targets.get_mut(&address).ok_or_else(missing)?;
    // Each level's copy starts at a multiple of 16 bytes in the staging buffer; the answer is
    // the levels' tight rows one after the other.
    let mut regions = Vec::with_capacity(extents.len());
    let (mut parts, mut bytes) = (Vec::with_capacity(extents.len()), 0);
    for (level, extent) in (0..).zip(extents) {
        let subresource = layers(aspect).mip_level(level).layer_count(count);
        regions.push(
            vk::BufferImageCopy::default()
                .buffer_offset(bytes)
                .image_subresource(subresource)
                .image_extent((*extent).into()),
        );
        let size = u64::from(extent.width) * u64::from(extent.height) * texel;
        let size = size * u64::from(count);
        parts.push((bytes as usize, size as usize));
        bytes = (bytes + size).next_multiple_of(16);
    }
    let staging = HostBuffer::read_back(&device.context, bytes)?;
    let (vulkan, image) = (device.context.device.clone(), &mut target.image);
    device.commands.run(None, None, |buffer| {
        let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        image.transition(buffer, reading);
        // SAFETY: the image is in the transfer layout, each region is inside its level, and
        // the staging buffer holds all of them, `texel` bytes a texel, the format's own size.
        unsafe {
            vulkan.cmd_copy_image_to_buffer(buffer, image.image, reading, staging.buffer, &regions)
        };
        Ok(())
    })?;
    let held = staging.bytes();
    let tight = parts
        .iter()
        .map(|&(start, size)| &held[start..start + size]);
    Ok(tight.flatten().copied().collect())
}

#[cfg(test)]
#[path = "tests/targets.rs"]
mod tests;
