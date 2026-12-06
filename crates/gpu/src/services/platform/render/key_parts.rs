//! The parts of a pipeline's key that come from one part of a draw each. As in
//! `pipeline_key`, **every field is named, never `..`**, so a new one doesn't compile until it
//! is in the key or is named as left out.

use ash::vk;

use crate::model::pipeline_state::Blend;
use crate::services::kept::Shared;
use crate::services::renderer::request::{
    Bound, ColorSpec, DepthSpec, StageRequest, TargetSpec, VertexStream,
};

/// A colour attachment: its place (the export index), its format, whether it blends, its
/// write mask, and its blend factors and functions.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Color {
    pub index: u32,
    pub format: vk::Format,
    pub enabled: bool,
    pub write_mask: u32,
    pub factors: [vk::BlendFactor; 4],
    pub functions: [vk::BlendOp; 2],
}

/// A colour output's part of the key.
pub(super) fn color(output: &ColorSpec) -> Color {
    let ColorSpec {
        index,
        target,
        blend,
        factors,
        functions,
        // Filled into a new target before the draw, not part of the pipeline.
        start: _,
    } = *output;
    // The factors and functions are the equations' in the device's terms.
    let Blend {
        enabled,
        write_mask,
        color: _,
        alpha: _,
    } = blend;
    Color {
        index,
        format: format(target),
        enabled,
        write_mask,
        factors,
        functions,
    }
}

/// A stage's set: each binding's number, type and count of descriptors.
pub(super) type Bindings = Vec<(u32, vk::DescriptorType, u32)>;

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

pub(super) fn kind(bound: &Bound) -> vk::DescriptorType {
    match bound {
        Bound::Storage(_) => vk::DescriptorType::STORAGE_BUFFER,
        Bound::Words(_) => vk::DescriptorType::UNIFORM_BUFFER,
        Bound::Texture(_) | Bound::Target(..) | Bound::Stored(..) | Bound::Textures(_) => {
            vk::DescriptorType::SAMPLED_IMAGE
        }
        Bound::Sampler(_) | Bound::Samplers(_) => vk::DescriptorType::SAMPLER,
    }
}

/// How many descriptors the binding is: one, or a table's.
pub(super) fn count(bound: &Bound) -> u32 {
    match bound {
        Bound::Textures(entries) => u32::try_from(entries.len()).unwrap_or(u32::MAX),
        Bound::Samplers(entries) => u32::try_from(entries.len()).unwrap_or(u32::MAX),
        _ => 1,
    }
}

pub(super) fn stage(stage: &StageRequest) -> (Shared<u32>, Bindings) {
    let StageRequest { spirv, bound } = stage;
    let bindings = (bound.iter()).map(|(number, bound)| (*number, kind(bound), count(bound)));
    (spirv.clone(), bindings.collect())
}

pub(super) fn face(state: &vk::StencilOpState) -> Face {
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

pub(super) fn stream(stream: &VertexStream) -> Stream {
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

/// A target's format. Its image, its size and its levels are the draw's, not the pipeline's.
pub(super) fn format(target: TargetSpec) -> vk::Format {
    let TargetSpec {
        format,
        address: _,
        width: _,
        height: _,
        levels: _,
        level: _,
    } = target;
    format
}

/// A depth target. The draw clears it itself.
pub(super) fn depth_target(depth: DepthSpec) -> TargetSpec {
    let DepthSpec {
        target,
        clear: _,
        stencil_clear: _,
    } = depth;
    target
}
