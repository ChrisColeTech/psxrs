//! What a new target holds. Nothing in the image is undefined, however small its first draw's
//! area is, and even when it is sampled before anything is drawn into it.

use ash::vk;

use super::RenderDevice;
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::platform::resources::{Commands, Image, range};

/// One value for a whole image.
#[derive(Clone, Copy)]
pub(super) struct Fill {
    pub color: [f32; 4],
    pub depth: f32,
    pub stencil: u32,
}

pub(super) const ZEROS: Fill = Fill {
    color: [0.0; 4],
    depth: 0.0,
    stencil: 0,
};

/// Fills every level, layer and aspect of the image, which nothing uses yet, and waits for
/// the device. The image is left ready to be sampled.
pub(super) fn fill(
    commands: &mut Commands,
    device: &ash::Device,
    image: &mut Image,
    value: Fill,
) -> Result<(), Error> {
    let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
    let whole = [range(image.aspect)];
    let color = vk::ClearColorValue {
        float32: value.color,
    };
    let depth = vk::ClearDepthStencilValue {
        depth: value.depth,
        stencil: value.stencil,
    };
    commands.run(None, None, |buffer| {
        image.transition(buffer, writing);
        let target = image.image;
        // SAFETY: the image is live, in the layout named and made to be copied into, the
        // range is all of it, and the value is of its kind.
        unsafe {
            if image.aspect == vk::ImageAspectFlags::COLOR {
                device.cmd_clear_color_image(buffer, target, writing, &color, &whole);
            } else {
                device.cmd_clear_depth_stencil_image(buffer, target, writing, &depth, &whole);
            }
        }
        image.transition(buffer, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
        Ok(())
    })
}

impl RenderDevice {
    /// Fills the colour target at `address` with `color` after every draw recorded before (a
    /// fast clear of a target already drawn into, `renderer/gfx10/dcc_fill.rs`). Answers
    /// false when the device has no colour target there.
    pub fn fill_target(&mut self, address: u64, color: [f32; 4]) -> Result<bool, Error> {
        self.finish(Flush::TargetCleared)?;
        let Some(target) = self.targets.get_mut(&address) else {
            return Ok(false);
        };
        if target.image.aspect != vk::ImageAspectFlags::COLOR {
            return Ok(false);
        }
        let value = Fill { color, ..ZEROS };
        fill(
            &mut self.fills,
            &self.context.device,
            &mut target.image,
            value,
        )?;
        // A part copied before the clear shows the old texels (`shared_parts.rs`).
        target.writes += 1;
        target.fresh = false;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/zeros.rs"]
mod tests;
