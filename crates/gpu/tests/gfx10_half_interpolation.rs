//! 16-bit interpolation on the device: a triangle with perspective (`support/perspective.rs`)
//! whose vertex program exports parameter 0's x as two 16-bit floats (its index and its w),
//! drawn with a pixel program that interpolates both halves with `v_interp_p1ll_f16` and
//! `v_interp_p2_f16` into one word. Every pixel against the perspective formula, rounded to 16
//! bits. Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`). `llvm-mc -mcpu=gfx1013` assembled the
//! words unless a comment says otherwise.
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
use gfx10_support::half_to_float;
use gpu::model;
use perspective::{EXPORT_WORDS, PARAMETER_EXPORT, PERSPECTIVE, weights};
use shader::{CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

const WIDTH: u32 = 16;
const HEIGHT: u32 = 10;

/// In place of `exp param0`: the index and w as two 16-bit floats, exported as x and y.
const PACKED_EXPORT: [u32; 3] = [
    0x5e10_0d02, // v_cvt_pkrtz_f16_f32 v8, v2, v6
    0xf800_020f, // exp param0, v8, v8, v7, v6
    0x0607_0808,
];

/// m0 from s0; both halves of `attr0.x` into the two halves of v2; `exp mrt0 v2 done vm`.
const PIXEL: [u32; 12] = [
    0xbefc_0300, // s_mov_b32 m0, s0
    0xd742_0002, // v_interp_p1ll_f16 v2, v0, attr0.x
    0x0202_0000,
    0xd75a_0002, // v_interp_p2_f16 v2, v1, attr0.x, v2
    0x040a_0200,
    0xd742_0003, // v_interp_p1ll_f16 v3, v0, attr0.x high
    0x0202_0100,
    // Not from llvm-mc (it takes no op_sel here): v_interp_p2_f16 v2, v1, attr0.x, v3 high
    // with op_sel bit 3, the result's high half
    0xd75a_4002,
    0x040e_0300,
    0xf800_1801,
    0x0000_0002,
    0xbf81_0000,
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

/// A pixel's center in clip space.
fn center(index: usize) -> [f32; 2] {
    let (x, y) = (index as u32 % WIDTH, index as u32 / WIDTH);
    let clip = |at: u32, size: u32| (2 * at + 1) as f32 / size as f32 - 1.0;
    [clip(x, WIDTH), clip(y, HEIGHT)]
}

#[test]
fn both_halves_are_interpolated_with_perspective() {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let mut words = PERSPECTIVE.to_vec();
    words.splice(
        PARAMETER_EXPORT..PARAMETER_EXPORT + EXPORT_WORDS,
        PACKED_EXPORT,
    );
    let vertex = translated(
        ShaderStage::Vertex,
        &words,
        ShaderRegisters::graphics(Vec::new(), 0),
    );
    // The perspective-center weights, and one 32-bit channel.
    let mut registers = ShaderRegisters::graphics(vec![0], 1 << 1);
    registers.color_formats = 1;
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
    let mut worst = [0.0_f32; 2];
    for (index, bits) in texels.iter().enumerate() {
        let (with_w, _) = weights(center(index));
        let at = |values: [f32; 3]| with_w.iter().zip(values).map(|(w, v)| w * v).sum::<f32>();
        let wanted = [at([0.0, 1.0, 2.0]), at([1.0, 2.0, 3.0])];
        let found = [half_to_float(bits & 0xffff), half_to_float(bits >> 16)];
        for half in 0..2 {
            // One 16-bit step at values up to 4 is 2^-8; the console's own rounding of P10
            // and P20 adds up to that again.
            let error = (found[half] - wanted[half]).abs();
            worst[half] = worst[half].max(error);
            assert!(
                error <= 2.0 / 256.0,
                "pixel {index} half {half}: {found:?}, {wanted:?}"
            );
        }
    }
    println!(
        "{} pixels; largest differences (index, w): {worst:?}",
        texels.len()
    );
}
