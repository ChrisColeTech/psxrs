//! Render targets: host images keyed by guest address.

use ash::vk;

use super::RenderDevice;
use super::zeros::{Fill, ZEROS, fill};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::new_targets::counted;
use crate::services::platform::resources::{HostBuffer, Image, Parts, four_byte_texels, layers};
use crate::services::renderer::request::TargetSpec;
use crate::services::renderer::textures::target_views::view_family;

pub(super) struct Target {
    pub spec: TargetSpec,
    pub image: Image,
    /// Nothing has drawn into it yet: it is all zeros.
    pub fresh: bool,
    /// The draws recorded into it so far. A part copied at one count shows what any later
    /// draw would copy until this changes (`parts.rs`, shared parts).
    pub writes: u64,
}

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
    /// The colour target at this address, with its format, when something was rendered into
    /// it. The caller has called `finish`.
    pub(in crate::services::platform) fn shown(
        &mut self,
        address: u64,
    ) -> Option<(vk::Format, &mut Image)> {
        let target = self.targets.get_mut(&address)?;
        let rendered = !target.fresh && target.image.aspect == vk::ImageAspectFlags::COLOR;
        rendered.then_some((target.spec.format, &mut target.image))
    }

    /// The colour targets something has drawn into, in address order.
    pub fn drawn_targets(&self) -> Vec<TargetSpec> {
        let color = vk::ImageAspectFlags::COLOR;
        let drawn = self.targets.values();
        let drawn = drawn.filter(|target| !target.fresh && target.image.aspect == color);
        let mut specs: Vec<TargetSpec> = drawn.map(|target| target.spec).collect();
        specs.sort_by_key(|spec| spec.address);
        specs
    }

    /// Makes sure the target exists with this shape; a target whose shape changed is new. **A
    /// new one is all zeros before anything uses it.** Its first draw may cover only part of
    /// it, and a draw may sample one whose own first draw was refused.
    pub(super) fn ensure(&mut self, spec: TargetSpec, depth: bool) -> Result<(), Error> {
        if self
            .targets
            .get(&spec.address)
            .is_some_and(|held| held.spec == spec)
        {
            return Ok(());
        }
        if self.targets.contains_key(&spec.address) {
            // Recorded draws may use the image that this one replaces.
            self.finish(Flush::TargetReplaced)?;
        }
        // A colour target may be sampled through its format's other number types.
        let views = match depth {
            true => &[],
            false => view_family(spec.format),
        };
        let (usage, aspect) = if depth {
            let stencil = match spec.has_stencil() {
                true => vk::ImageAspectFlags::STENCIL,
                false => vk::ImageAspectFlags::empty(),
            };
            (
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                    | vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_DST,
                vk::ImageAspectFlags::DEPTH | stencil,
            )
        } else {
            (
                vk::ImageUsageFlags::COLOR_ATTACHMENT
                    | vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_SRC
                    | vk::ImageUsageFlags::TRANSFER_DST,
                vk::ImageAspectFlags::COLOR,
            )
        };
        let extent = vk::Extent2D {
            width: spec.width,
            height: spec.height,
        };
        let image = counted(self.targets.contains_key(&spec.address), || {
            let parts = Parts {
                levels: 1,
                layers: 1,
                depth: None,
                line: false,
                views,
            };
            let context = &self.context;
            let mut image = Image::with_parts(context, spec.format, extent, parts, usage, aspect)?;
            let device = &self.context.device;
            #[cfg(test)]
            if let Some(value) = self.dirty {
                fill(&mut self.fills, device, &mut image, value)?;
            }
            fill(&mut self.fills, device, &mut image, ZEROS)?;
            Ok::<_, Error>(image)
        })?;
        let fresh = true;
        let target = Target {
            spec,
            image,
            fresh,
            writes: 0,
        };
        self.targets.insert(spec.address, target);
        Ok(())
    }

    /// `ensure` for a colour target, which holds `start` if nothing has drawn into it yet (a
    /// DCC fast clear before its first draw, `gfx10/dcc_start.rs`); zeros without one.
    pub(super) fn ensure_from(
        &mut self,
        spec: TargetSpec,
        start: Option<[f32; 4]>,
    ) -> Result<(), Error> {
        self.ensure(spec, false)?;
        let (Some(color), Some(target)) = (start, self.targets.get_mut(&spec.address)) else {
            return Ok(());
        };
        if !target.fresh {
            return Ok(());
        }
        let value = Fill { color, ..ZEROS };
        fill(
            &mut self.fills,
            &self.context.device,
            &mut target.image,
            value,
        )
    }

    /// The top-left `width` x `height` texels of the colour target at `address`, as tight rows
    /// of its own bytes; `None` when nothing was rendered there.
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
        let color = vk::ImageAspectFlags::COLOR;
        if target.image.aspect != color || target.fresh {
            return Ok(None);
        }
        let extent = vk::Extent2D {
            width: width.min(target.spec.width),
            height: height.min(target.spec.height),
        };
        let bytes = read_bytes(target.spec.format, extent)?;
        let staging = HostBuffer::read_back(&self.context, bytes)?;
        let (device, image) = (self.context.device.clone(), &mut target.image);
        self.commands.run(None, None, |buffer| {
            let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            image.transition(buffer, reading);
            let region = [vk::BufferImageCopy::default()
                .image_subresource(layers(color))
                .image_extent(extent.into())];
            // SAFETY: the image is in the transfer layout, the region is inside it, and the
            // staging buffer holds width x height texels of its format (`read_bytes`).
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

#[cfg(test)]
#[path = "tests/targets.rs"]
mod tests;
