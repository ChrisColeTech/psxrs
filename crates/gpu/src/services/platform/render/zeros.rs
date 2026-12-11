//! What a new target holds. Nothing in the image is undefined, however small its first draw's
//! area is, and even when it is sampled before anything is drawn into it.

use ash::vk;

use super::RenderDevice;
use super::held::unwaited::Unwaited;
use crate::model::Error;
use crate::services::completion::Done;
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

/// Every level of an image.
pub(super) const ALL_LEVELS: (u32, u32) = (0, vk::REMAINING_MIP_LEVELS);

/// Fills these planes (depth alone, of a depth and stencil image) and levels (the first and
/// how many) of the image, and waits for the device. The image is left ready to be sampled.
pub(super) fn fill_planes(
    commands: &mut Commands,
    device: &ash::Device,
    image: &mut Image,
    value: Fill,
    planes: (vk::ImageAspectFlags, (u32, u32)),
) -> Result<(), Error> {
    commands.run(None, None, |buffer| {
        record(buffer, device, image, value, planes);
        Ok(())
    })
}

/// `fill_planes`, sent and not waited for: the device fills the image before it runs anything
/// sent later. The image must be held until the answer is done.
pub(super) fn fill_unwaited(
    unwaited: &mut Unwaited,
    device: &ash::Device,
    image: &mut Image,
    value: Fill,
    planes: (vk::ImageAspectFlags, (u32, u32)),
) -> Result<Done, Error> {
    unwaited.run(|buffer| record(buffer, device, image, value, planes))
}

fn record(
    buffer: vk::CommandBuffer,
    device: &ash::Device,
    image: &mut Image,
    value: Fill,
    (planes, (first, levels)): (vk::ImageAspectFlags, (u32, u32)),
) {
    let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
    let whole = [range(planes).base_mip_level(first).level_count(levels)];
    let color = vk::ClearColorValue {
        float32: value.color,
    };
    let depth = vk::ClearDepthStencilValue {
        depth: value.depth,
        stencil: value.stencil,
    };
    image.transition(buffer, writing);
    let target = image.image;
    // SAFETY: the image is live, in the layout named and made to be copied into, the range is
    // all of it, and the value is of its kind.
    unsafe {
        if image.aspect == vk::ImageAspectFlags::COLOR {
            device.cmd_clear_color_image(buffer, target, writing, &color, &whole);
        } else {
            device.cmd_clear_depth_stencil_image(buffer, target, writing, &depth, &whole);
        }
    }
    image.transition(buffer, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
}

impl RenderDevice {
    /// Fills `level` of the colour target at `address` with `color` after every draw recorded
    /// before (a fast clear of a target already drawn into, `renderer/gfx10/dcc_fill.rs`).
    /// Answers false when the device has no colour target there.
    pub fn fill_target(
        &mut self,
        address: u64,
        color: [f32; 4],
        level: u32,
    ) -> Result<bool, Error> {
        self.finish(Flush::TargetCleared)?;
        let Some(target) = self.targets.get_mut(&address) else {
            return Ok(false);
        };
        if target.image.aspect != vk::ImageAspectFlags::COLOR || level >= target.spec.levels {
            return Ok(false);
        }
        let (value, device) = (Fill { color, ..ZEROS }, &self.context.device);
        let planes = (target.image.aspect, (level, 1));
        fill_planes(&mut self.fills, device, &mut target.image, value, planes)?;
        // A part copied before the clear shows the old texels (`shared_parts.rs`).
        target.writes += 1;
        target.fresh = false;
        Ok(true)
    }

    /// Fills the depth plane of `level` of the depth target at `address` with `depth` after
    /// every draw recorded before, and keeps its stencil (HTILE rewritten by a dispatch,
    /// `renderer/gfx10/htile_fill.rs`). Answers false when the device has no depth target there.
    pub fn fill_depth(&mut self, address: u64, depth: f32, level: u32) -> Result<bool, Error> {
        self.finish(Flush::TargetCleared)?;
        let Some(target) = self.targets.get_mut(&address) else {
            return Ok(false);
        };
        let depth_plane = target.image.aspect.contains(vk::ImageAspectFlags::DEPTH);
        if !depth_plane || level >= target.spec.levels {
            return Ok(false);
        }
        let (value, device) = (Fill { depth, ..ZEROS }, &self.context.device);
        let planes = (vk::ImageAspectFlags::DEPTH, (level, 1));
        fill_planes(&mut self.fills, device, &mut target.image, value, planes)?;
        target.writes += 1;
        target.fresh = false;
        Ok(true)
    }

    /// Fills every level of the stencil plane of the depth target at `address` with `stencil`
    /// after every draw recorded before, and keeps its depth (a dispatch filled the plane's
    /// memory, `renderer/gfx10/stencil_fill.rs`). Answers false when the device has no depth
    /// target with a stencil plane there.
    pub fn fill_stencil(&mut self, address: u64, stencil: u32) -> Result<bool, Error> {
        self.finish(Flush::TargetCleared)?;
        let Some(target) = self.targets.get_mut(&address) else {
            return Ok(false);
        };
        let plane = target.image.aspect.contains(vk::ImageAspectFlags::STENCIL);
        if !plane {
            return Ok(false);
        }
        let (value, device) = (Fill { stencil, ..ZEROS }, &self.context.device);
        let planes = (vk::ImageAspectFlags::STENCIL, ALL_LEVELS);
        fill_planes(&mut self.fills, device, &mut target.image, value, planes)?;
        target.writes += 1;
        target.fresh = false;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/zeros.rs"]
mod tests;
