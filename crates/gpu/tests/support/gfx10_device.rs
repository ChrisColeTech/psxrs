//! Draws with two translated programs on physical device 1 and reads the target back. The
//! test that uses this also declares `constants`, `services` and `model`.

use std::sync::Arc;

use ash::vk;
use gpu::formats::spirv::relink;
use gpu::model::pipeline_state::{Blend, DepthTest, Raster, Scissor, Viewport};
use shader::CompiledShader;

use crate::constants::PHYSICAL_DEVICE_INDEX;
use crate::services::platform::{Context, RenderDevice};
use crate::services::renderer::request::{Bound, DrawRequest, StageRequest, TargetSpec};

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
    /// The first vertex and the number of vertices.
    pub vertices: (i32, u32),
}

/// The memory a program's only buffer reads, from its first dword.
pub fn buffer(program: &CompiledShader, words: &[u32]) -> (u32, Bound) {
    let [buffer] = program.resources.buffers.as_slice() else {
        panic!("{:?}", program.resources.buffers);
    };
    let bytes = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    (buffer.binding, Bound::Storage(bytes))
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
        let context = Context::create(PHYSICAL_DEVICE_INDEX).expect("physical device 1");
        let driver = context.properties.driver_version;
        let name = context.device_name().expect("a device name");
        Self {
            device: RenderDevice::create(&Arc::new(context)).expect("a render device"),
            name: format!("physical device {PHYSICAL_DEVICE_INDEX}, {name}, driver {driver}"),
            next: 0x1000,
        }
    }

    /// Draws into a new target, which starts as zeros, and returns its texels, row by row.
    pub fn draw(&mut self, draw: Draw<'_>) -> Vec<u32> {
        let (width, height) = draw.size;
        let address = self.next;
        self.next += 0x1000;
        // As the renderer does: the vertex program's resources are in set 0, the pixel
        // program's in set 1.
        let stage = |program: &CompiledShader, set: u32, bound: Bindings| StageRequest {
            spirv: relink(&program.spirv, set, &Some).expect("a module"),
            bound,
        };
        let (one, zero) = (vk::BlendFactor::ONE, vk::BlendFactor::ZERO);
        let request = DrawRequest {
            color: Some(TargetSpec {
                address,
                width,
                height,
                format: draw.format,
            }),
            depth: None,
            extent: vk::Extent2D { width, height },
            stencil: None,
            vertex: stage(draw.vertex, 0, draw.vertex_bindings),
            pixel: stage(draw.pixel, 1, draw.pixel_bindings),
            streams: Vec::new(),
            indices: None,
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
            },
            blend: Blend {
                enabled: false,
                color: (1, 0, 0),
                alpha: (1, 0, 0),
                write_mask: 0xf,
            },
            blend_factors: [one, zero, one, zero],
            blend_functions: [vk::BlendOp::ADD; 2],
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
