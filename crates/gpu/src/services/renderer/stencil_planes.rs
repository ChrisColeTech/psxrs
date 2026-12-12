//! Which drawn target a texture at a guest address reads: the target there, or the depth
//! target whose stencil plane is there. On the console the DB writes the stencil plane to its
//! own memory and a T# at that address reads it; psxrs keeps the plane in the depth image's
//! stencil aspect and never in memory (gfx7), so such a T# is bound as that aspect
//! (`platform/render/stencil_views.rs`), as a texture over a drawn target is bound as its
//! image. reference-matched: shadPS4 `texture_cache/texture_cache.cpp:838-865` (a depth
//! image's stencil address is tied to it), `renderer_vulkan/vk_rasterizer.cpp:962-967` (a
//! texture there is redirected to the depth-stencil image, for draws and dispatches alike).

use std::collections::{HashMap, HashSet};

use super::request::{DepthSpec, DrawRequest};

/// Each noted depth target's stencil plane: plane address to depth target address.
#[derive(Default)]
pub(crate) struct StencilPlanes {
    depth_of: HashMap<u64, u64>,
}

impl StencilPlanes {
    /// A draw's depth target and its plane: a later texture at the plane reads it. A target
    /// named again with another plane (or none) no longer answers for its old one.
    pub fn note(&mut self, depth: &DepthSpec) {
        let at = depth.target.address;
        let plane = depth.stencil_plane.filter(|plane| *plane != at);
        if plane.is_some_and(|plane| self.depth_of.get(&plane) == Some(&at)) {
            return;
        }
        self.depth_of.retain(|_, target| *target != at);
        if let Some(plane) = plane {
            self.depth_of.insert(plane, at);
        }
    }

    /// The depth target whose stencil plane is at `address`.
    pub fn depth_of(&self, address: u64) -> Option<u64> {
        self.depth_of.get(&address).copied()
    }
}

/// The targets of every draw so far and their stencil planes, noted before each is recorded
/// (the recorder's, read without the device's lock).
#[derive(Default)]
pub(crate) struct DrawnTargets {
    targets: HashSet<u64>,
    planes: StencilPlanes,
}

impl DrawnTargets {
    pub fn note(&mut self, request: &DrawRequest) {
        self.targets
            .extend(request.drawn_into().map(|it| it.address));
        if let Some(depth) = &request.depth {
            self.planes.note(depth);
        }
    }

    /// A target made outside any draw, from a draw's record (`draw_replay.rs`); `depth` when
    /// it is a depth target, with its stencil plane.
    pub fn note_made(&mut self, address: u64, depth: Option<&DepthSpec>) {
        self.targets.insert(address);
        if let Some(depth) = depth {
            self.planes.note(depth);
        }
    }

    pub fn has(&self, address: u64) -> bool {
        self.targets.contains(&address)
    }

    /// The target a texture at `address` reads, `drawn` (the draw's own targets) among them.
    pub fn sampled_target(&self, address: u64, drawn: &[u64]) -> Option<u64> {
        match drawn.contains(&address) || self.has(address) {
            true => Some(address),
            false => self.planes.depth_of(address),
        }
    }
}

#[cfg(test)]
#[path = "tests/stencil_planes.rs"]
mod tests;
