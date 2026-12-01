//! Everything that a draw's pipeline and its layout are made from. **`Pipeline::create` is
//! given this and no request**, so a pipeline can't have anything that its key leaves out.
//! The draw sets its scissor and blend constants as it is recorded (`record`).

use ash::vk;

use crate::model::pipeline_state::{Blend, DepthTest, Raster, Viewport};
use crate::services::kept::Shared;
use crate::services::renderer::request::{
    Bound, DrawRequest, StageRequest, TargetSpec, VertexStream,
};

/// A stage's set: each binding's number and type.
pub(super) type Bindings = Vec<(u32, vk::DescriptorType)>;

/// A vertex stream's layout, without its bytes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Stream {
    pub location: u32,
    pub format: vk::Format,
    pub stride: u32,
    pub offset: u32,
    pub per_instance: bool,
}

/// A face's stencil operations, then its masks and reference.
pub(super) type Face = ([vk::StencilOp; 3], vk::CompareOp, [u32; 3]);

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct PipelineKey {
    pub vertex: (Shared<u32>, Bindings),
    pub geometry: Option<Shared<u32>>,
    pub pixel: Option<(Shared<u32>, Bindings)>,
    pub streams: Vec<Stream>,
    pub topology: vk::PrimitiveTopology,
    /// The viewport's six numbers, as their bits: x, y, width, height, least and greatest
    /// depth. Nothing limits them here.
    pub viewport: [u32; 6],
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

pub(super) fn kind(bound: &Bound) -> vk::DescriptorType {
    match bound {
        Bound::Storage(_) => vk::DescriptorType::STORAGE_BUFFER,
        Bound::Words(_) => vk::DescriptorType::UNIFORM_BUFFER,
        Bound::Texture(_) | Bound::Target(..) => vk::DescriptorType::SAMPLED_IMAGE,
        Bound::Sampler(_) => vk::DescriptorType::SAMPLER,
    }
}

fn stage(stage: &StageRequest) -> (Shared<u32>, Bindings) {
    let StageRequest { spirv, bound } = stage;
    let bindings = bound.iter().map(|(number, bound)| (*number, kind(bound)));
    (spirv.clone(), bindings.collect())
}

fn face(state: &vk::StencilOpState) -> Face {
    let vk::StencilOpState {
        fail_op,
        pass_op,
        depth_fail_op,
        compare_op,
        compare_mask,
        write_mask,
        reference,
    } = *state;
    let numbers = [compare_mask, write_mask, reference];
    ([fail_op, pass_op, depth_fail_op], compare_op, numbers)
}

fn stream(stream: &VertexStream) -> Stream {
    let VertexStream {
        location,
        format,
        stride,
        offset,
        per_instance,
        bytes: _,
    } = *stream;
    Stream {
        location,
        format,
        stride,
        offset,
        per_instance,
    }
}

impl PipelineKey {
    /// Every field is named, so a new one can't be left out without a decision.
    pub fn new(request: &DrawRequest) -> Self {
        let DrawRequest {
            color,
            depth,
            stencil,
            vertex,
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
        let depth = depth.map(|depth| depth.target);
        Self {
            vertex: stage(vertex),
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
            color: color.map(|spec| spec.format),
            depth: depth.map(|spec| spec.format),
            has_stencil: depth.as_ref().is_some_and(TargetSpec::has_stencil),
        }
    }
}

#[cfg(test)]
#[path = "tests/pipeline_key.rs"]
mod tests;
