//! Render targets: host images keyed by guest address. Reading one back: `target_read.rs`.

#[path = "target_read.rs"]
pub(super) mod target_read;

use ash::vk;

use super::RenderDevice;
use super::stored::stored_surfaces::storage_usage;
use super::zeros::{Fill, ZEROS, fill, fill_planes};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::new_targets::counted;
use crate::services::platform::resources::{Image, Parts};
use crate::services::renderer::request::{DrawRequest, TargetSpec};
use crate::services::renderer::textures::target_views::view_family;

pub(super) struct Target {
    pub spec: TargetSpec,
    pub image: Image,
    /// Nothing has drawn into it yet: it is all zeros.
    pub fresh: bool,
    /// The draws recorded into it so far. A part copied at one count shows what any later
    /// draw would copy until this changes (`parts.rs`, shared parts).
    pub writes: u64,
    /// A kept table has shown it: from then on it is drawn into and sampled in the
    /// feedback-loop layout (`table_targets.rs`).
    pub in_table: bool,
}

impl Target {
    /// The layout a draw samples it in.
    pub fn sampled_layout(&self) -> vk::ImageLayout {
        match self.in_table {
            true => vk::ImageLayout::ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT,
            false => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        }
    }

    /// The layout a draw draws into it in, `usual` unless a kept table has shown it.
    pub fn drawn_layout(&self, usual: vk::ImageLayout) -> vk::ImageLayout {
        match self.in_table {
            true => vk::ImageLayout::ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT,
            false => usual,
        }
    }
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
        if let Some(held) = self.targets.get_mut(&spec.address)
            && held.spec.same_image(&spec)
        {
            // Another level of the same image is drawn into.
            held.spec = spec;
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
                // Read back when a dispatch reads the stencil plane's memory (`target_read.rs`).
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                    | vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC,
                vk::ImageAspectFlags::DEPTH | stencil,
            )
        } else {
            // A dispatch may store to it (`stored_surfaces.rs`).
            (
                vk::ImageUsageFlags::COLOR_ATTACHMENT
                    | vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_SRC
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | storage_usage(&self.context, spec.format),
                vk::ImageAspectFlags::COLOR,
            )
        };
        // Any target may come to be in a kept table, and then in the feedback-loop layout.
        let usage = match self.context.supported.feedback_loop {
            true => usage | vk::ImageUsageFlags::ATTACHMENT_FEEDBACK_LOOP_EXT,
            false => usage,
        };
        let extent = vk::Extent2D {
            width: spec.width,
            height: spec.height,
        };
        let image = counted(self.targets.contains_key(&spec.address), || {
            let parts = Parts {
                levels: spec.levels,
                layers: spec.layers,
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
            in_table: false,
        };
        self.targets.insert(spec.address, target);
        Ok(())
    }

    /// The request's targets, each holding what the request says it starts with.
    pub(super) fn ensure_targets(&mut self, request: &DrawRequest) -> Result<(), Error> {
        for color in &request.colors {
            let start = color.start.map(|color| Fill { color, ..ZEROS });
            self.ensure_from(color.target, false, start)?;
        }
        if let Some(spec) = &request.depth {
            let start = request.depth_start.map(|(depth, stencil)| Fill {
                depth,
                stencil,
                ..ZEROS
            });
            self.ensure_from(spec.target, true, start)?;
        }
        Ok(())
    }

    /// `ensure`, and a target that nothing has drawn into yet holds `start`: a colour target's
    /// DCC fast clear before its first draw (`gfx10/dcc_start.rs`), a depth surface's cleared
    /// HTILE and one stencil value (`gfx10/depth_start.rs`); zeros without one. With levels,
    /// `start` is the drawn level's, which the renderer gives only for a level nothing drew
    /// into: only that level is filled, after the draws recorded before.
    pub(super) fn ensure_from(
        &mut self,
        spec: TargetSpec,
        depth: bool,
        start: Option<Fill>,
    ) -> Result<(), Error> {
        self.ensure(spec, depth)?;
        let Some(value) = start else {
            return Ok(());
        };
        let fresh = self.targets.get(&spec.address).is_some_and(|it| it.fresh);
        if !fresh && spec.levels == 1 {
            return Ok(());
        }
        if !fresh {
            self.finish(Flush::TargetCleared)?;
        }
        let Some(target) = self.targets.get_mut(&spec.address) else {
            return Ok(());
        };
        let planes = (target.image.aspect, (spec.level, 1));
        let device = &self.context.device;
        fill_planes(&mut self.fills, device, &mut target.image, value, planes)
    }
}
