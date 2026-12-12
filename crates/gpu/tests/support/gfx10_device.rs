//! Draws with two translated programs on physical device 1 and reads the target back. The
//! test that uses this also declares `constants`, `services` and `model`.

use std::sync::Arc;

use ash::vk;
use gpu::formats::spirv::relink;
use gpu::model::pipeline_state::{Blend, DepthTest, Raster, Scissor, Viewport};
use shader::CompiledShader;

use crate::services::platform::{Context, RenderDevice};
use crate::services::renderer::request::{
    Bound, ColorSpec, DrawRequest, StageRequest, StreamBytes, TargetSpec,
};

/// A vertex program with one triangle over the whole target: the toolkit's prologue, then
/// corners (-1, 1), (-1, -3) and (3, 1). `llvm-mc -mcpu=gfx1013` assembled the words.
pub const COVER: [u32; 29] = [
    0xbfa0_0001,
    0x93eb_ff03,
    0x0008_0008,
    0x8700_ff03,
    0x0000_00ff,
    0x8f6a_8c6b,
    0x887c_6a00,
    0xbf80_0000,
    0xbf90_0009,
    0x81ea_6bc0,
    0x90fe_6ac1,
    0xf800_0941,
    0x0000_0000,
    0x81ea_00c0,
    0xbf8c_ff0f,
    0x90fe_6ac1,
    0x3600_0a81, // v_and_b32 v0, 1, v5
    0x3602_0a82, // v_and_b32 v1, 2, v5
    0x7e00_0b00, // v_cvt_f32_i32 v0, v0
    0x7e02_0b01, // v_cvt_f32_i32 v1, v1
    0xd541_0003, // v_mad_f32 v3, v1, 2.0, -1.0
    0x03cd_e901,
    0xd541_0004, // v_mad_f32 v4, v0, -4.0, 1.0
    0x03c9_ef00,
    0x7e0e_0280, // v_mov_b32 v7, 0
    0x7e0c_02f2, // v_mov_b32 v6, 1.0
    0xf800_08cf, // exp pos0, v3, v4, v7, v6 done
    0x0607_0403,
    0xbf81_0000, // s_endpgm
];

/// Set by the opt-in GPU runs.
pub fn enabled() -> bool {
    std::env::var("PSXRS_VULKAN").as_deref() == Ok("1")
}

/// What a draw binds to one program, by binding number.
pub type Bindings = Vec<(u32, Bound)>;

pub struct Draw<'a> {
    pub vertex: &'a CompiledShader,
    pub vertex_bindings: Bindings,
    pub pixel: &'a CompiledShader,
    pub pixel_bindings: Bindings,
    /// A format of four bytes.
    pub format: vk::Format,
    pub size: (u32, u32),
    pub topology: vk::PrimitiveTopology,
    /// The first vertex, or what is added to every index, and the number of vertices.
    pub vertices: (i32, u32),
    /// None for a draw without an index buffer.
    pub indices: &'a [u16],
}

/// The memory a program's only buffer reads, from its first dword.
pub fn buffer(program: &CompiledShader, words: &[u32]) -> (u32, Bound) {
    let [buffer] = program.resources.buffers.as_slice() else {
        panic!("{:?}", program.resources.buffers);
    };
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    (buffer.binding, Bound::Storage(bytes.into()))
}

/// The user data a program computes with, as its block of draw words.
pub fn user_words(program: &CompiledShader, user_data: &[u32]) -> Bindings {
    let Some(binding) = program.resources.words_binding else {
        return Vec::new();
    };
    let mut words = program.resources.words.clone();
    words.sort_by_key(|word| word.index);
    let bytes = words.iter().flat_map(|word| {
        assert!(word.location.hops.is_empty(), "{}", word.location);
        user_data[usize::from(word.location.register)].to_le_bytes()
    });
    vec![(binding, Bound::Words(bytes.collect()))]
}

pub struct Device {
    device: RenderDevice,
    pub name: String,
    /// The address of the next draw's target, which no draw has used.
    next: u64,
}

impl Device {
    pub fn create() -> Self {
        let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
        let (driver, bus) = (context.properties.driver_version, context.place.bus);
        let name = context.device_name().expect("a device name");
        Self {
            device: RenderDevice::create(&Arc::new(context)).expect("a render device"),
            name: format!("PCI bus {bus:02x}, {name}, driver {driver}"),
            next: 0x1000,
        }
    }

    /// The address of the next draw's target; the one before's is 0x1000 lower.
    pub fn next_target(&self) -> u64 {
        self.next
    }

    /// Draws into a new target, which starts as zeros, and returns its texels, row by row.
    pub fn draw(&mut self, draw: Draw<'_>) -> Vec<u32> {
        self.draw_shaped(draw, None)
    }

    /// As `draw`; with `mesh`, `vertex` is a mesh program drawn as `vertices.1` workgroups.
    pub fn draw_shaped(&mut self, draw: Draw<'_>, mesh: Option<shader::MeshShape>) -> Vec<u32> {
        let (width, height) = draw.size;
        let address = self.next;
        self.next += 0x1000;
        // As the renderer does: the vertex program's resources are in set 0, the pixel
        // program's in set 1.
        let stage = |program: &CompiledShader, set: u32, bound: Bindings| StageRequest {
            spirv: relink(&program.spirv, set, &Some).expect("a module").into(),
            bound,
            trace: None,
        };
        let (one, zero) = (vk::BlendFactor::ONE, vk::BlendFactor::ZERO);
        let target = TargetSpec {
            address,
            width,
            height,
            format: draw.format,
            levels: 1,
            level: 0,
            layers: 1,
            layer: 0,
        };
        let blend = Blend {
            enabled: false,
            color: (1, 0, 0),
            alpha: (1, 0, 0),
            write_mask: 0xf,
        };
        let request = DrawRequest {
            feedback: Vec::new(),
            colors: vec![ColorSpec {
                index: 0,
                target,
                start: None,
                blend,
                factors: [one, zero, one, zero],
                functions: [vk::BlendOp::ADD; 2],
            }],
            depth_start: None,
            mesh,
            depth: None,
            extent: vk::Extent2D { width, height },
            stencil: None,
            vertex: stage(draw.vertex, 0, draw.vertex_bindings),
            geometry: None,
            pixel: Some(stage(draw.pixel, 1, draw.pixel_bindings)),
            streams: Vec::new(),
            indices: (!draw.indices.is_empty()).then(|| {
                let bytes = draw.indices.iter().flat_map(|index| index.to_le_bytes());
                (StreamBytes::Read(bytes.collect()), vk::IndexType::UINT16)
            }),
            topology: draw.topology,
            count: draw.vertices.1,
            instances: 1,
            vertex_offset: draw.vertices.0,
            viewport: Viewport {
                x: 0.0,
                y: 0.0,
                width: width as f32,
                height: height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            },
            scissor: Scissor {
                left: 0,
                top: 0,
                right: width as i32,
                bottom: height as i32,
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
        };
        self.device.draw(&request).expect("the draw");
        let read = self.device.read_target(address, width, height);
        let bytes = read.expect("a read-back").expect("a drawn target");
        let texels = bytes.as_chunks::<4>().0.iter();
        let texels: Vec<u32> = texels.map(|texel| u32::from_le_bytes(*texel)).collect();
        assert_eq!(texels.len(), (width * height) as usize);
        texels
    }
}
