//! One render pass kept open across the draws of a batch that draw into the same attachments
//! and need nothing recorded between them. A host choice, not the console's (it has no render
//! passes): a tile GPU loads and stores every attachment at each pass, so a pass a draw cost
//! First Light's level ~0.1 ms of device time a draw (docs/waves/M7.md §28.7). Inside one pass
//! draws are in raster order for their attachments, as the console's are.
//!
//! A draw continues the open pass only when its attachments, layouts and area are the pass's,
//! it records nothing outside rendering (no layout change, part copy, storage target or count),
//! it samples no target the pass draws into, and the draw before it wrote no memory but its
//! attachments (a later draw may read what it stored, which needs a barrier).
//!
//! A depth target a draw tests against and samples through a copy (`depth_read::copied_depth`)
//! is not sampled itself, so it neither changes layout nor is a target the pass draws into
//! that the draw samples: when the copy is one an earlier draw made (`shared_parts.rs`), the
//! draw continues the pass. First Light's ten sea draws were a pass each (DEV5-FL).

use std::collections::HashMap;

use ash::vk;

#[path = "pass_causes.rs"]
pub(super) mod causes;

use super::Target;
use super::depth_read::copied_depth;
use super::objects::DrawObjects;
use crate::services::renderer::request::{Bound, DrawRequest};

/// A pass's attachments (colour places in order, then depth and whether stencil is attached)
/// and its area.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct PassKey {
    pub colors: Vec<Option<(vk::ImageView, vk::ImageLayout)>>,
    pub depth: Option<(vk::ImageView, vk::ImageLayout, bool)>,
    pub extent: (u32, u32),
}

struct Open {
    key: PassKey,
    /// The targets it draws into, by address.
    attached: Vec<u64>,
    /// A draw in it wrote memory besides its attachments.
    wrote: bool,
    /// What the last draw in it bound (`pass_bound.rs`).
    bound: Option<bound::Bound>,
}

#[path = "pass_bound.rs"]
pub(super) mod bound;

impl Open {
    /// Whether the draw samples a target this pass draws into, itself and not a copy of it.
    fn sampled_by(
        &self,
        request: &DrawRequest,
        objects: &DrawObjects,
        targets: &HashMap<u64, Target>,
    ) -> bool {
        let copied = copied_depth(request, objects, targets);
        let mut sampled = objects.sampled_targets.iter().chain(&objects.table_targets);
        sampled.any(|address| Some(*address) != copied && self.attached.contains(address))
    }
}

/// The batch's open pass, if any.
#[derive(Default)]
pub(super) struct Pass(
    Option<Open>,
    #[cfg(target_os = "macos")] pub(super) Option<Box<super::recorder_map::Map>>,
);

impl Pass {
    /// Ends the open pass, if any.
    pub fn close(&mut self, device: &ash::Device, buffer: vk::CommandBuffer) {
        if self.0.take().is_some() {
            #[cfg(target_os = "macos")]
            let start = super::recorder_map::stamp(self);
            // SAFETY: the buffer is recording inside the rendering this pass began.
            unsafe { device.cmd_end_rendering(buffer) };
            #[cfg(target_os = "macos")]
            if let Some(map) = &mut self.1 {
                map.close(start);
            }
        }
    }

    /// Forgets the pass of a command buffer that is being discarded.
    pub fn forget(&mut self) {
        self.0 = None;
    }

    /// Whether the draw continues the open pass (see the module's rules).
    pub fn continues(
        &self,
        key: &PassKey,
        request: &DrawRequest,
        objects: &DrawObjects,
        targets: &HashMap<u64, Target>,
    ) -> bool {
        let Some(open) = &self.0 else {
            return false;
        };
        if open.wrote || open.key != *key || outside(request, objects, targets) {
            return false;
        }
        !open.sampled_by(request, objects, targets)
    }

    /// Why the draw does not continue the open pass, or that it does, for the diagnostic
    /// count (`pass_causes.rs`).
    pub fn cause(
        &self,
        key: &PassKey,
        request: &DrawRequest,
        objects: &DrawObjects,
        targets: &HashMap<u64, Target>,
    ) -> &'static str {
        let Some(open) = &self.0 else {
            return "none open";
        };
        match () {
            () if open.wrote => "the draw before wrote memory",
            () if open.key != *key => "other attachments",
            () if !objects.parts.is_empty() => "a part copy",
            () if counts(objects) => "counted",
            () if outside(request, objects, targets) => "a layout change or storage target",
            () if open.sampled_by(request, objects, targets) => "samples its target",
            () => "continued",
        }
    }

    /// The draw just recorded began this pass or continued it, and leaves it open.
    pub fn opened(&mut self, key: PassKey, request: &DrawRequest, objects: &DrawObjects) {
        let wrote = writes_memory(request, objects);
        let attached = request.drawn_into().map(|spec| spec.address).collect();
        match &mut self.0 {
            Some(open) if open.key == key => open.wrote |= wrote,
            _ => {
                self.0 = Some(Open {
                    key,
                    attached,
                    wrote,
                    bound: None,
                })
            }
        }
    }
}

/// Whether the draw records anything outside rendering before it draws, or counts.
fn outside(request: &DrawRequest, objects: &DrawObjects, targets: &HashMap<u64, Target>) -> bool {
    // As `record::draw` samples them (a conservative superset: any change ends the pass).
    let feedback_loop = objects.context.supported.feedback_loop;
    let read_depth = objects.sampled_depth(request).filter(|_| feedback_loop);
    let copied = copied_depth(request, objects, targets);
    let sampled = objects.sampled_targets.iter().chain(&objects.table_targets);
    let moved = sampled.filter(|it| Some(**it) != copied).any(|address| {
        targets.get(address).is_none_or(|target| {
            let wanted = target.sampled_by(read_depth == Some(*address));
            target.image.layout != wanted
        })
    });
    moved
        || !objects.parts.is_empty()
        || !objects.storage_targets.is_empty()
        || objects.samples.is_some()
        || objects.rectangles.is_some()
}

/// Whether the draw writes memory besides its attachments: guest ranges it stores to, the GDS,
/// or storage images.
fn writes_memory(request: &DrawRequest, objects: &DrawObjects) -> bool {
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    let mut bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
    !objects.stored.is_empty()
        || !objects.storage_targets.is_empty()
        || bound.any(|(_, it)| matches!(it, Bound::Gds(_) | Bound::StorageImage(_)))
}

/// Whether the draw counts samples or rectangles, so its pass ends with it.
pub(super) fn counts(objects: &DrawObjects) -> bool {
    objects.samples.is_some() || objects.rectangles.is_some()
}
