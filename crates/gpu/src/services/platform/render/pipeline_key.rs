//! Everything that a draw's pipeline and its layout are made from. **`Pipeline::create` is
//! given this and no request**, so a pipeline can't have anything that its key leaves out.
//! The draw sets its scissor and blend constants as it is recorded (`record`).
//!
//! To add state: give `DrawRequest` (or a type it holds) the field. Nothing compiles until
//! `PipelineKey::new` or `key_parts` names it: put it in `PipelineKey`, as its exact bits. Then
//! nothing compiles until `pipeline::create` names it, and the gate refuses it unused.
//!
//! Nothing stops these two, so look for them in review:
//! - **A field that is named and left out on purpose** (`field: _`). Say why beside it.
//! - **State that isn't in the request**, such as a constant in `create` or something read
//!   from `Context`. A constant is the same for every pipeline. Of `Context`, making a
//!   pipeline and its layouts reads only `device`, the device that makes them. It can't change
//!   during a run: a `RenderDevice` is given its `Context` once, and nothing replaces it or
//!   its device. **Read something else there only if it's fixed when the device is created.**
//!   What can differ from draw to draw belongs in the request.

use ash::vk;

use super::key_parts::{Bindings, Face, Stream, depth_target, face, format, stage, stream};
use crate::model::pipeline_state::{Blend, DepthTest, Raster, Viewport};
use crate::services::kept::Shared;
use crate::services::renderer::request::{DrawRequest, TargetSpec};

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct PipelineKey {
    pub vertex: (Shared<u32>, Bindings),
    /// `vertex` is a mesh program, and the pipeline has no vertex input.
    pub mesh: bool,
    pub geometry: Option<Shared<u32>>,
    pub pixel: Option<(Shared<u32>, Bindings)>,
    pub streams: Vec<Stream>,
    pub topology: vk::PrimitiveTopology,
    /// The viewport's six numbers, as their bits: x, y, width, height, least and greatest
    /// depth. Nothing limits them here.
    pub viewport: [u32; 6],
    /// Whole, so a new field of it is in the key as soon as there is one.
    pub raster: Raster,
    pub blend_enabled: bool,
    pub write_mask: u32,
    pub blend_factors: [vk::BlendFactor; 4],
    pub blend_functions: [vk::BlendOp; 2],
    /// Whether depth is tested, whether it is written, and how it is compared.
    pub depth_test: (bool, bool, u32),
    /// The front and the back, when the stencil test is on.
    pub stencil: Option<[Face; 2]>,
    pub color: Option<vk::Format>,
    pub depth: Option<vk::Format>,
    pub has_stencil: bool,
}

impl PipelineKey {
    /// **Every field of the request is named here, never `..`.** One that isn't in the key is
    /// named as left out, with the reason.
    pub fn new(request: &DrawRequest) -> Self {
        let DrawRequest {
            color,
            depth,
            stencil,
            vertex,
            mesh,
            geometry,
            pixel,
            streams,
            topology,
            viewport,
            raster,
            blend,
            blend_factors,
            blend_functions,
            depth_test,
            // Set, bound or given to the draw as it is recorded.
            extent: _,
            indices: _,
            count: _,
            instances: _,
            vertex_offset: _,
            scissor: _,
            blend_constants: _,
            // Filled into a new target before the draw, not part of the pipeline.
            color_start: _,
            depth_start: _,
        } = request;
        let Viewport {
            x,
            y,
            width,
            height,
            min_depth,
            max_depth,
        } = *viewport;
        // The factors and functions above are the equations' in the device's terms. The
        // stencil state above is there only when its test is on.
        let Blend {
            enabled,
            write_mask,
            color: _,
            alpha: _,
        } = *blend;
        let DepthTest {
            test,
            write,
            compare,
            stencil: _,
        } = *depth_test;
        let depth = depth.map(depth_target);
        Self {
            vertex: stage(vertex),
            mesh: mesh.is_some(),
            geometry: geometry.clone().map(Shared::from),
            pixel: pixel.as_ref().map(stage),
            streams: streams.iter().map(stream).collect(),
            topology: *topology,
            viewport: [x, y, width, height, min_depth, max_depth].map(f32::to_bits),
            raster: *raster,
            blend_enabled: enabled,
            write_mask,
            blend_factors: *blend_factors,
            blend_functions: *blend_functions,
            depth_test: (test, write, compare),
            stencil: stencil.map(|(front, back)| [face(&front), face(&back)]),
            color: color.map(format),
            depth: depth.map(format),
            has_stencil: depth.as_ref().is_some_and(TargetSpec::has_stencil),
        }
    }
}

#[cfg(test)]
#[path = "tests/pipeline_key.rs"]
mod tests;
