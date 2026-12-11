#![allow(clippy::expect_used)]

//! Draws in the device's terms, for this folder's device tests (`PSXRS_VULKAN=1`).

use std::sync::Arc;

use ash::vk;
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::RenderDevice;
use crate::model::pipeline_state::{Blend, DepthTest, Raster, Scissor, Viewport};
use crate::services::kept::Shared;
use crate::services::platform::context::Context;
use crate::services::renderer::request::{ColorSpec, DrawRequest, StageRequest, TargetSpec};

pub const SIDE: u32 = 64;
pub const AT: u64 = 0x1000;
pub const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// A triangle over the whole target (`texture_scene`). Word 10 moves z into v5.
const COVER: [u32; 17] = [
    0x3602_0081,
    0x2c04_0081,
    0x7e02_0d01,
    0x7e04_0d02,
    0x1002_02f4,
    0x1004_04f4,
    0xd282_0003,
    0x03cd_e901,
    0xd282_0004,
    0x03cd_e902,
    0x7e0a_0280,
    0x7e0c_02f2,
    0xf800_08cf,
    0x0605_0403,
    0xf800_020f,
    0x0605_0201,
    0xbf81_0000,
];

pub fn module(stage: ShaderStage, code: &[u32]) -> Shared<u32> {
    let compiled = shader::compile(&ShaderBinary {
        generation: Generation::Gfx7,
        stage,
        code: code.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::graphics(Vec::new(), 2),
    });
    compiled.expect("a module").spirv.into()
}

/// The covering triangle with z as this inline constant: 0x80 is 0.0 and 0xf0 is 0.5.
pub fn cover(z: u32) -> Shared<u32> {
    let mut code = COVER;
    code[10] = 0x7e0a_0200 | z;
    module(ShaderStage::Vertex, &code)
}

/// Draws one colour over the columns before `right` of a square target.
pub fn draw((address, side): (u64, u32), color: [f32; 4], right: u32) -> DrawRequest {
    let mut code = Vec::new();
    for (register, value) in (0..).zip(color) {
        // v_mov_b32 v0 to v3, literal
        code.extend([0x7e00_02ff | register << 17, value.to_bits()]);
    }
    code.extend([0xf800_180f, 0x0302_0100, 0xbf81_0000]);
    let stage = |spirv| StageRequest {
        spirv,
        bound: Vec::new(),
        trace: None,
    };
    let (one, zero) = (vk::BlendFactor::ONE, vk::BlendFactor::ZERO);
    let target = TargetSpec {
        address,
        width: side,
        height: side,
        format: vk::Format::R8G8B8A8_UNORM,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    };
    DrawRequest {
        feedback: Vec::new(),
        colors: vec![ColorSpec {
            index: 0,
            target,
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
        depth: None,
        extent: vk::Extent2D {
            width: side,
            height: side,
        },
        stencil: None,
        vertex: stage(cover(0x80)),
        geometry: None,
        pixel: Some(stage(module(ShaderStage::Pixel, &code))),
        streams: Vec::new(),
        indices: None,
        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
        count: 3,
        instances: 1,
        vertex_offset: 0,
        viewport: Viewport {
            x: 0.0,
            y: 0.0,
            width: side as f32,
            height: side as f32,
            min_depth: 0.0,
            max_depth: 1.0,
        },
        scissor: Scissor {
            left: 0,
            top: 0,
            right: right as i32,
            bottom: side as i32,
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
            conservative: false,
        },
        blend_constants: [0.0; 4],
        depth_test: DepthTest {
            test: false,
            write: false,
            compare: 0,
            stencil: false,
        },
    }
}

/// A device, when the device tests are on.
pub fn device() -> Option<RenderDevice> {
    std::env::var_os("PSXRS_VULKAN")?;
    let context = Arc::new(Context::create_selected().expect("device"));
    Some(RenderDevice::create(&context).expect("a render device"))
}
