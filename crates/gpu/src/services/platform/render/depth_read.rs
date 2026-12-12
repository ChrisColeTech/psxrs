//! A draw that samples its own depth target and doesn't write its depth (Second Son's
//! full-screen passes read depth under a stencil test): the target is attached with its depth
//! plane read-only, the stencil plane still written, and sampled in that same layout. Any other
//! target a draw both draws into and samples is refused by name.
//! reference-matched: shadPS4 `renderer_vulkan/vk_rasterizer.cpp:1196-1213` (a depth target
//! with stencil writes and no depth writes is attached in `DepthReadOnlyStencilAttachment`).

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use crate::model::Error;
use crate::services::renderer::request::DrawRequest;

impl Target {
    /// The layout a depth target is both attached and sampled in by a draw that samples it and
    /// doesn't write its depth.
    pub fn depth_read_layout(&self) -> vk::ImageLayout {
        match (self.in_table, self.spec.has_stencil()) {
            (true, _) => vk::ImageLayout::ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT,
            (false, true) => vk::ImageLayout::DEPTH_READ_ONLY_STENCIL_ATTACHMENT_OPTIMAL,
            (false, false) => vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
        }
    }

    /// The layout the draw samples it in: `own_depth` when it is the draw's read-only depth.
    pub fn sampled_by(&self, own_depth: bool) -> vk::ImageLayout {
        match own_depth {
            true => self.depth_read_layout(),
            false => self.sampled_layout(),
        }
    }
}

impl DrawObjects {
    /// The draw's depth target when it samples it and doesn't write its depth.
    pub(super) fn sampled_depth(&self, request: &DrawRequest) -> Option<u64> {
        let read = request.read_only_depth();
        read.filter(|address| self.sampled_targets.contains(address))
    }
}

/// The depth target the draw tests against and samples through a copy (`sets::target`): its
/// read-only depth on a device with no attachment feedback loop, unless a kept table shows
/// it. The target itself is then never sampled: it stays attached in the ordinary layout.
pub(super) fn copied_depth(
    request: &DrawRequest,
    objects: &DrawObjects,
    targets: &HashMap<u64, Target>,
) -> Option<u64> {
    let feedback_loop = objects.context.supported.feedback_loop;
    let shown = |address: &u64| targets.get(address).is_some_and(|target| target.in_table);
    let read = request.read_only_depth();
    read.filter(|address| !feedback_loop && !shown(address))
}

/// Refuses a draw that samples a target it writes, unless the recorder has marked it
/// (`request.feedback`: the draw samples a copy made before it, `parts.rs`).
pub(super) fn refuse_own(request: &DrawRequest, sampled: &[u64]) -> Result<(), Error> {
    // A developer's bisect (`PSXRS_DIAG_REFUSE_OWN_DEPTH`): is sampling the attached
    // read-only depth the hang's cause?
    if let Some(address) = request.read_only_depth()
        && sampled.contains(&address)
        && crate::services::renderer::draw_trace::refuse_own_depth()
    {
        return Err(Error::Unsupported(format!(
            "a draw that samples its own read-only depth at {address:#x} \
             (PSXRS_DIAG_REFUSE_OWN_DEPTH)"
        )));
    }
    let mut written = request.written_targets();
    let feedback = &request.feedback;
    match written.find(|address| sampled.contains(address) && !feedback.contains(address)) {
        Some(address) => Err(Error::Unsupported(format!(
            "a draw that samples its own target at {address:#x}"
        ))),
        None => Ok(()),
    }
}
