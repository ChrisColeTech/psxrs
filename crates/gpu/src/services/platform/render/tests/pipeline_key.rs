#![allow(clippy::expect_used)]

//! Each thing that a pipeline is made from is in its key, and what a draw sets itself isn't.

use std::collections::HashSet;

use ash::vk;

use super::PipelineKey;
use crate::model::pipeline_state::{Blend, DepthTest, Raster, Scissor, Viewport};
use crate::services::renderer::request::{
    Bound, ColorSpec, DepthSpec, DrawRequest, StageRequest, StreamBytes, TargetSpec, VertexStream,
};

fn target(address: u64, format: vk::Format) -> TargetSpec {
    TargetSpec {
        address,
        width: 64,
        height: 64,
        format,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    }
}

fn request() -> DrawRequest {
    let stage = |word| StageRequest {
        spirv: vec![word].into(),
        bound: vec![(0, Bound::Storage(vec![0; 4]))],
        trace: None,
    };
    let (one, zero) = (vk::BlendFactor::ONE, vk::BlendFactor::ZERO);
    let face = vk::StencilOpState::default();
    DrawRequest {
        feedback: Vec::new(),
        colors: vec![ColorSpec {
            index: 0,
            target: target(0x1000, vk::Format::B8G8R8A8_UNORM),
            start: None,
            blend: Blend {
                enabled: false,
                color: (1, 0, 0),
                alpha: (1, 0, 0),
                write_mask: 0xf,
            },
            factors: [one, zero, one, zero],
            functions: [vk::BlendOp::ADD; 2],
        }],
        depth_start: None,
        mesh: None,
        depth: Some(DepthSpec {
            target: target(0x2000, vk::Format::D32_SFLOAT_S8_UINT),
            clear: None,
            stencil_clear: None,
        }),
        extent: vk::Extent2D::default(),
        stencil: Some((face, face)),
        vertex: stage(1),
        geometry: None,
        pixel: Some(stage(2)),
        streams: vec![VertexStream {
            location: 0,
            format: vk::Format::R32_SFLOAT,
            stride: 4,
            offset: 0,
            per_instance: false,
            bytes: vec![0; 4].into(),
        }],
        indices: None,
        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
        count: 3,
        instances: 1,
        vertex_offset: 0,
        viewport: Viewport {
            x: 0.0,
            y: 0.0,
            width: 64.0,
            height: 64.0,
            min_depth: 0.0,
            max_depth: 1.0,
        },
        scissor: Scissor {
            left: 0,
            top: 0,
            right: 64,
            bottom: 64,
        },
        raster: Raster {
            cull_front: false,
            cull_back: false,
            front_clockwise: false,
            polygon_mode: 2,
            clip_disabled: false,
            depth_minus_one_to_one: false,
            depth_clamp: None,
            depth_bias: None,
        },
        blend_constants: [0.0; 4],
        depth_test: DepthTest {
            test: true,
            write: true,
            compare: 1,
            stencil: false,
        },
    }
}

type Change = fn(&mut DrawRequest);

fn stencil(it: &mut DrawRequest) -> &mut (vk::StencilOpState, vk::StencilOpState) {
    it.stencil.as_mut().expect("a stencil state")
}

/// The first colour output.
fn c(it: &mut DrawRequest) -> &mut ColorSpec {
    &mut it.colors[0]
}

/// A second colour output, at export `index`, into another target.
fn second(it: &mut DrawRequest, index: u32) {
    let mut other = it.colors[0];
    (other.index, other.target.address) = (index, 0x3000);
    it.colors.push(other);
}

const IN_THE_KEY: &[Change] = &[
    |it| it.vertex.spirv = vec![3].into(),
    |it| it.vertex.bound[0].0 = 1,
    |it| it.vertex.bound[0].1 = Bound::Words(vec![0; 4]),
    |it| it.vertex.bound.clear(),
    |it| it.geometry = Some(vec![4]),
    |it| it.pixel = None,
    |it| it.pixel.as_mut().expect("a stage").spirv = vec![3].into(),
    |it| it.pixel.as_mut().expect("a stage").bound[0].0 = 1,
    |it| it.streams.clear(),
    |it| it.streams[0].location = 1,
    |it| it.streams[0].format = vk::Format::R32_UINT,
    |it| it.streams[0].stride = 8,
    |it| it.streams[0].offset = 4,
    |it| it.streams[0].per_instance = true,
    |it| it.topology = vk::PrimitiveTopology::LINE_LIST,
    |it| it.viewport.x = 1.0,
    |it| it.viewport.y = 1.0,
    |it| it.viewport.width = 32.0,
    |it| it.viewport.height = -64.0,
    // A PS5 range of -1 to 1: the PS4's is 0 to 1.
    |it| (it.viewport.min_depth, it.viewport.max_depth) = (-1.0, 1.0),
    |it| it.viewport.min_depth = -0.0,
    |it| it.viewport.max_depth = 2.0,
    |it| it.raster.cull_front = true,
    |it| it.raster.cull_back = true,
    |it| it.raster.front_clockwise = true,
    |it| it.raster.clip_disabled = true,
    |it| it.raster.depth_minus_one_to_one = true,
    // Draws that differ only in the clamp, also by its sign of zero.
    |it| it.raster.depth_clamp = Some([0, 1f32.to_bits()]),
    |it| it.raster.depth_clamp = Some([0, 0.5f32.to_bits()]),
    |it| it.raster.depth_clamp = Some([(-0f32).to_bits(), 1f32.to_bits()]),
    |it| c(it).blend.enabled = true,
    |it| c(it).blend.write_mask = 7,
    |it| c(it).factors[0] = vk::BlendFactor::SRC_ALPHA,
    |it| c(it).factors[1] = vk::BlendFactor::SRC_ALPHA,
    |it| c(it).factors[2] = vk::BlendFactor::SRC_ALPHA,
    |it| c(it).factors[3] = vk::BlendFactor::SRC_ALPHA,
    |it| c(it).functions[0] = vk::BlendOp::MAX,
    |it| c(it).functions[1] = vk::BlendOp::MAX,
    // More outputs, and where each is: every export index has its own attachment.
    |it| c(it).index = 1,
    |it| second(it, 1),
    |it| second(it, 2),
    |it| {
        second(it, 7);
        it.colors[1].blend.enabled = true;
    },
    |it| {
        second(it, 1);
        it.colors[1].target.format = vk::Format::R16G16B16A16_SFLOAT;
    },
    |it| it.depth_test.test = false,
    |it| it.depth_test.write = false,
    |it| it.depth_test.compare = 2,
    |it| it.stencil = None,
    |it| stencil(it).0.fail_op = vk::StencilOp::INVERT,
    |it| stencil(it).0.pass_op = vk::StencilOp::INVERT,
    |it| stencil(it).0.depth_fail_op = vk::StencilOp::INVERT,
    |it| stencil(it).0.compare_op = vk::CompareOp::ALWAYS,
    |it| stencil(it).0.compare_mask = 1,
    |it| stencil(it).0.write_mask = 1,
    |it| stencil(it).0.reference = 1,
    |it| stencil(it).1.reference = 1,
    |it| it.colors.clear(),
    |it| c(it).target.format = vk::Format::R8G8B8A8_UNORM,
    |it| it.depth = None,
    |it| it.depth.as_mut().expect("depth").target.format = vk::Format::D32_SFLOAT,
];

/// What the draw sets or binds as it is recorded, and what the device's terms replace.
const NOT_IN_THE_KEY: &[Change] = &[
    |it| it.vertex.bound[0].1 = Bound::Storage(vec![1; 8]),
    |it| it.streams[0].bytes = vec![1; 8].into(),
    |it| it.indices = Some((StreamBytes::Read(vec![0; 2]), vk::IndexType::UINT16)),
    |it| (it.count, it.instances, it.vertex_offset) = (6, 2, 1),
    |it| it.extent.width = 8,
    |it| it.scissor.right = 8,
    |it| it.blend_constants = [1.0; 4],
    |it| (c(it).blend.color, c(it).blend.alpha) = ((0, 1, 0), (0, 1, 0)),
    |it| it.depth_test.stencil = true,
    |it| c(it).target.address = 0x3000,
    |it| (c(it).target.levels, c(it).target.level) = (4, 2),
    |it| c(it).start = Some([1.0; 4]),
    |it| it.depth.as_mut().expect("depth").clear = Some(1.0),
    |it| it.depth.as_mut().expect("depth").stencil_clear = Some(1),
];

#[test]
fn each_state_has_a_key_of_its_own() {
    let key = |change: &Change| {
        let mut request = request();
        change(&mut request);
        PipelineKey::new(&request)
    };
    let unchanged = PipelineKey::new(&request());
    let mut keys = HashSet::from([unchanged.clone()]);
    for (index, change) in IN_THE_KEY.iter().enumerate() {
        assert!(keys.insert(key(change)), "change {index} isn't in the key");
        assert!(keys.contains(&key(change)), "change {index} made again");
    }
    for (index, change) in NOT_IN_THE_KEY.iter().enumerate() {
        assert!(key(change) == unchanged, "change {index} is in the key");
    }
}
