//! **Diagnostic, never for play** (docs/waves/DEV5-FL.md, `PSXRS_DIAG_DRAW_RECORD`): a target
//! made with the texels a draw's record kept of it, so the record's draw tests, blends with
//! and samples what the game's draw did (`renderer/draw_replay.rs`). The other way round is
//! `stored/diag_read.rs`.

use ash::vk;

use super::super::RenderDevice;
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::platform::resources::{HostBuffer, layers};
use crate::services::renderer::request::TargetSpec;

impl RenderDevice {
    /// The target the device keeps at `address`, and whether it is a depth target.
    pub fn diag_target(&self, address: u64) -> Option<(TargetSpec, bool)> {
        let target = self.targets.get(&address)?;
        let depth = target.image.aspect.contains(vk::ImageAspectFlags::DEPTH);
        Some((target.spec, depth))
    }

    /// Makes the target `spec` (as a draw would) and puts level 0's `texels` (tight rows of
    /// its colour or its depth) and `stencil` (a byte a texel) in it; an empty plane is left
    /// as a new target has it. Each plane must be the whole level.
    pub fn diag_write_target(
        &mut self,
        spec: TargetSpec,
        depth: bool,
        texels: &[u8],
        stencil: &[u8],
    ) -> Result<(), Error> {
        self.finish(Flush::TargetShown)?;
        self.ensure(spec, depth)?;
        let count = u64::from(spec.width) * u64::from(spec.height);
        let first = match depth {
            true => (vk::ImageAspectFlags::DEPTH, 4),
            false => {
                let texel = super::super::stored::diag_read::colour_bytes(spec.format);
                let unknown = || {
                    let text = format!("a diagnostic write of a target of {:?}", spec.format);
                    Error::Unsupported(text)
                };
                (vk::ImageAspectFlags::COLOR, texel.ok_or_else(unknown)?)
            }
        };
        let planes = [
            (first, texels),
            ((vk::ImageAspectFlags::STENCIL, 1), stencil),
        ];
        let planes = planes.iter().filter(|(_, bytes)| !bytes.is_empty());
        let (mut regions, mut size) = (Vec::new(), 0u64);
        for ((aspect, texel), bytes) in planes.clone() {
            if bytes.len() as u64 != count * texel {
                let (held, at) = (bytes.len(), spec.address);
                let text = format!(
                    "{held} bytes for the {aspect:?} plane of the target at {at:#x}, which \
                     holds {count} texels of {texel}"
                );
                return Err(Error::Request(text));
            }
            let extent = vk::Extent2D {
                width: spec.width,
                height: spec.height,
            };
            regions.push(
                vk::BufferImageCopy::default()
                    .buffer_offset(size)
                    .image_subresource(layers(*aspect))
                    .image_extent(extent.into()),
            );
            size = (size + bytes.len() as u64).next_multiple_of(16);
        }
        if regions.is_empty() {
            return Ok(());
        }
        let usage = vk::BufferUsageFlags::TRANSFER_SRC;
        let mut staging = HostBuffer::create(&self.context, size, usage)?;
        for (region, (_, bytes)) in regions.iter().zip(planes) {
            let start = region.buffer_offset as usize;
            staging.bytes_mut()[start..start + bytes.len()].copy_from_slice(bytes);
        }
        let missing = || Error::Driver(format!("no target at {:#x}", spec.address));
        let target = self.targets.get_mut(&spec.address).ok_or_else(missing)?;
        let (vulkan, image) = (self.context.device.clone(), &mut target.image);
        self.commands.run(None, None, |buffer| {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            image.transition(buffer, writing);
            // SAFETY: the image is in the transfer layout and was made to be copied into;
            // each region is the whole of level 0 and its plane's bytes, checked above to be
            // that many, are in the staging buffer, which lives until the device is done.
            unsafe {
                vulkan.cmd_copy_buffer_to_image(
                    buffer,
                    staging.buffer,
                    image.image,
                    writing,
                    &regions,
                )
            };
            image.transition(buffer, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            Ok(())
        })?;
        target.fresh = false;
        target.writes += 1;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/diag_write.rs"]
mod tests;
