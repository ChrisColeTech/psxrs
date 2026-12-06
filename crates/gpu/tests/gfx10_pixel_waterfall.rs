//! A pixel draw on the device that reads the ancillary input and runs a waterfall loop, as
//! GTA VI's pixel programs do (docs/waves/RDNA.md batches 11 and 13): each pixel picks one of
//! v10 to v13 by its window x `& 3` through `v_movrels_b32`, in the loop of `s_ff1_i32_b64`
//! and `v_readlane_b32` over a copy of EXEC, and adds ten times the primitive class the
//! ancillary input holds (2, triangles). Every pixel against `(x & 3) + 1 + 20`. Opt-in:
//! `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/perspective.rs"]
mod perspective;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_device::{Device, Draw, enabled};
use gpu::model;
use perspective::PERSPECTIVE;
use shader::{CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

const WIDTH: u32 = 16;
const HEIGHT: u32 = 8;
/// The perspective-center weights (v0, v1), position x (v2) and the ancillary input (v3).
const INPUTS: u32 = 1 << 1 | 1 << 8 | 1 << 13;

const PIXEL: [u32; 27] = [
    0x360e_0683, // v_and_b32 v7, 3, v3: the primitive class
    0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
    0x360a_0a83, // v_and_b32 v5, 3, v5
    0x7e14_02f2, // v_mov_b32 v10, 1.0
    0x7e16_02f4, // v_mov_b32 v11, 2.0
    0x7e18_02ff, // v_mov_b32 v12, 3.0
    0x4040_0000,
    0x7e1a_02f6, // v_mov_b32 v13, 4.0
    0xbe86_047e, // s_mov_b64 s[6:7], exec
    0xbe88_1406, // s_ff1_i32_b64 s8, s[6:7]
    0xd760_0010, // v_readlane_b32 s16, v5, s8
    0x0200_1105,
    0x7d84_0af9, // v_cmp_eq_u32_sdwa s[10:11], s16, v5 (as the shader's waterfall test)
    0x0686_8a10,
    0xbe8c_240a, // s_and_saveexec_b64 s[12:13], s[10:11]
    0xbf88_0002, // s_cbranch_execz 2
    0xbefc_0310, // s_mov_b32 m0, s16
    0x7e00_870a, // v_movrels_b32 v0, v10
    0x8a86_0a06, // s_andn2_b64 s[6:7], s[6:7], s[10:11]
    0xbefe_040c, // s_mov_b64 exec, s[12:13]
    0xbf85_fff4, // s_cbranch_scc1 back to s_ff1
    0x7e0e_0d07, // v_cvt_f32_u32 v7, v7
    0x5600_0eff, // v_fmac_f32 v0, 10.0, v7
    0x4120_0000,
    0xf800_1801, // exp mrt0, v0, off, off, off done vm
    0x0000_0000,
    0xbf81_0000, // s_endpgm
];

fn translated(stage: ShaderStage, words: &[u32], registers: ShaderRegisters) -> CompiledShader {
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    compile(&binary).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn a_waterfall_loop_and_the_ancillary_input_in_a_pixel_draw() {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let vertex = translated(
        ShaderStage::Vertex,
        &PERSPECTIVE,
        ShaderRegisters::graphics(Vec::new(), 0),
    );
    let mut registers = ShaderRegisters::graphics(Vec::new(), INPUTS);
    registers.color_formats = 1;
    registers.wave_size = 64;
    (registers.target_layers, registers.per_sample) = (Some(1), Some(false));
    registers.primitive_class = Some(2);
    let pixel = translated(ShaderStage::Pixel, &PIXEL, registers);
    let mut device = Device::create();
    println!("{}", device.name);
    let texels = device.draw(Draw {
        vertex: &vertex,
        vertex_bindings: Vec::new(),
        pixel: &pixel,
        pixel_bindings: Vec::new(),
        format: Format::R32_SFLOAT,
        size: (WIDTH, HEIGHT),
        topology: PrimitiveTopology::TRIANGLE_LIST,
        vertices: (0, 3),
        indices: &[],
    });
    let mut wrong = 0;
    for (index, bits) in texels.iter().enumerate() {
        let x = index as u32 % WIDTH;
        let wanted = ((x & 3) + 21) as f32;
        if f32::from_bits(*bits) != wanted {
            wrong += 1;
            println!("pixel {index}: {}, not {wanted}", f32::from_bits(*bits));
        }
    }
    println!("{} pixels, {wrong} wrong", texels.len());
    assert_eq!(wrong, 0);
}
