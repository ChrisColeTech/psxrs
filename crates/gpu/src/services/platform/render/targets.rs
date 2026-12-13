//! Render targets: host images keyed by guest address. Reading one back: `target_read.rs`.

#[path = "diag_write.rs"]
mod diag_write;
#[path = "target_read.rs"]
pub(super) mod target_read;
#[path = "target_starts.rs"]
mod target_starts;

use ash::vk;

use super::RenderDevice;
use super::stored::stored_surfaces::storage_usage;
use super::zeros::{ALL_LEVELS, ZEROS, fill_unwaited};
use crate::model::Error;
use crate::services::completion::Done;
use crate::services::new_targets::counted;
use crate::services::platform::resources::{Image, Parts};
use crate::services::renderer::request::TargetSpec;
use crate::services::renderer::textures::target_views::view_family;

pub(super) struct Target {
    #[cfg(target_os = "macos")]
    pub(super) generation: u64,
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
    /// What the device must finish before the image goes: its fills sent and not waited for
    /// (`unwaited.rs`), and the draws sent when it was replaced.
    pub pending: Vec<Done>,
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
        // Recorded draws may use the image that this one replaces: they are sent, and the
        // image is held until the device has finished them (`target_starts.rs`).
        let replaced = self.replace(spec.address)?;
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
        let image = counted(replaced, || {
            let parts = Parts {
                levels: spec.levels,
                layers: spec.layers,
                depth: None,
                line: false,
                views,
            };
            let context = &self.context;
            let mut image = Image::with_parts(context, spec.format, extent, parts, usage, aspect)?;
            let (device, all) = (&self.context.device, (aspect, ALL_LEVELS));
            #[cfg(test)]
            if let Some(value) = self.dirty {
                fill_unwaited(&mut self.held.unwaited, device, &mut image, value, all)?;
            }
            let filled = fill_unwaited(&mut self.held.unwaited, device, &mut image, ZEROS, all)?;
            Ok::<_, Error>((image, filled))
        })?;
        let (image, filled) = image;
        let fresh = true;
        let target = Target {
            #[cfg(target_os = "macos")]
            generation: super::recorder_map::generation(),
            spec,
            image,
            fresh,
            writes: 0,
            in_table: false,
            pending: vec![filled],
        };
        self.targets.insert(spec.address, target);
        Ok(())
    }
}
