//! A pixel program's scalars follow the wave, on the device (docs/waves/RDNA.md batches 7 and
//! 8): hand-written pixel programs drawn by the renderer's own device over a 4 x 4 target, so
//! that the 16 pixels of the one triangle share one subgroup (a wave the console could have
//! filled with them), and every pixel's exported dword against what the ISA gives for that
//! wave. A scalar written in a block only some lanes run, a loop whose lanes leave at
//! different turns and the scalar read after it, and `s_cbranch_vccz` over a VCC that differs
//! between the lanes. Each in a wave of 32 and of 64. Opt-in: `PSXRS_VULKAN=1` (and
//! `PSXRS_GPU_BUS`). The words were assembled by hand from the ISA's encodings.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "support/perspective.rs"]
mod perspective;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_device::{Device, Draw, enabled};
use gpu::model;
use perspective::PERSPECTIVE;
use shader::{CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

const SIZE: u32 = 4;
const RUNS: usize = 3;
/// The perspective-center weights (v0, v1) and position x (v2).
const INPUTS: u32 = 1 << 1 | 1 << 8;
/// v_cvt_f32_u32 v0, v0; exp mrt0, v0, off, off, off done vm; s_endpgm
const EXPORT: [u32; 4] = [0x7e00_0d00, 0xf800_1801, 0x0000_0000, 0xbf81_0000];
/// `v_cvt_u32_f32 v8, v2`: the pixel's column, which is 0 to 3.
const COLUMN: u32 = 0x7e10_0f02;
/// `v_mov_b32 v0, s5`
const EXPORT_S5: u32 = 0x7e00_0205;

/// s4 = 0, s5 = 0; LOOP: `v_cmp_gt_u32 vcc, s4, v8` (the column is below s4), the lanes that
/// have it run `s_add_u32 s5, s5, 1`, round while s4 < 3: one wave's turns with a lane on are
/// 2 (s4 = 1 and 2), a lane's own are 2, 1, 0 and 0.
const LOOP: [u32; 11] = [
    0xbe84_0380, // s_mov_b32 s4, 0
    0xbe85_0380, // s_mov_b32 s5, 0
    0x7d88_1004, // v_cmp_gt_u32 vcc, s4, v8
    0xbe86_246a, // s_and_saveexec_b64 s[6:7], vcc
    0xbf88_0001, // s_cbranch_execz 1
    0x8005_8105, // s_add_u32 s5, s5, 1
    0x88fe_067e, // s_or_b64 exec, exec, s[6:7]
    0x8004_8104, // s_add_u32 s4, s4, 1
    0xbf0a_8304, // s_cmp_lt_u32 s4, 3
    0xbf85_fff8, // s_cbranch_scc1 back to the compare
    EXPORT_S5,
];

/// s5 = 3; the lanes with `column < N` run `s_mov_b32 s5, 7`; v0 = s5.
fn block(limit: u32) -> Vec<u32> {
    vec![
        0xbe85_0383,                  // s_mov_b32 s5, 3
        0x7d88_1000 | (0x80 + limit), // v_cmp_gt_u32 vcc, N, v8
        0xbe86_246a,                  // s_and_saveexec_b64 s[6:7], vcc
        0xbf88_0001,                  // s_cbranch_execz 1
        0xbe85_0387,                  // s_mov_b32 s5, 7
        0x88fe_067e,                  // s_or_b64 exec, exec, s[6:7]
        EXPORT_S5,
    ]
}

/// s5 = 3, v1 = 0; the lanes with `column < N` set VCC; `s_cbranch_vccz` past `s_mov_b32 s5,
/// 9` and `v_mov_b32 v1, 7`; v0 = s5 + v1.
fn vote(limit: u32) -> Vec<u32> {
    vec![
        0xbe85_0383,                  // s_mov_b32 s5, 3
        0x7e02_0280,                  // v_mov_b32 v1, 0
        0x7d88_1000 | (0x80 + limit), // v_cmp_gt_u32 vcc, N, v8
        0xbf86_0002,                  // s_cbranch_vccz 2
        0xbe85_0389,                  // s_mov_b32 s5, 9
        0x7e02_0287,                  // v_mov_b32 v1, 7
        0x4a00_0205,                  // v_add_nc_u32 v0, s5, v1
    ]
}

fn translated(stage: ShaderStage, words: &[u32], registers: ShaderRegisters) -> CompiledShader {
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    compile(&binary).unwrap_or_else(|error| panic!("{error}"))
}

fn pixel(body: &[u32], wave: u32) -> CompiledShader {
    let words = [&[COLUMN][..], body, &EXPORT].concat();
    let mut registers = ShaderRegisters::graphics(Vec::new(), INPUTS);
    registers.color_formats = 1;
    registers.wave_size = wave;
    (registers.target_layers, registers.per_sample) = (Some(1), Some(false));
    translated(ShaderStage::Pixel, &words, registers)
}

#[test]
fn a_pixel_wave_s_scalars_are_the_waves_on_the_device() {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let registers = ShaderRegisters::graphics(Vec::new(), 0);
    let vertex = translated(ShaderStage::Vertex, &PERSPECTIVE, registers);
    let mut device = Device::create();
    println!("{}", device.name);
    let cases: Vec<(&str, Vec<u32>, u32)> = vec![
        ("the loop's turns", LOOP.to_vec(), 2),
        ("a block some lanes run", block(2), 7),
        ("a block every lane runs", block(4), 7),
        ("a block no lane runs", block(0), 3),
        ("vccz, some lanes' VCC", vote(2), 16),
        ("vccz, every lane's VCC", vote(4), 16),
        ("vccz, no lane's VCC", vote(0), 3),
    ];
    let (mut total, mut wrong_total) = (0, 0);
    for wave in [32, 64] {
        for (case, body, wanted) in &cases {
            let pixel = pixel(body, wave);
            for run in 0..RUNS {
                let texels = device.draw(Draw {
                    vertex: &vertex,
                    vertex_bindings: Vec::new(),
                    pixel: &pixel,
                    pixel_bindings: Vec::new(),
                    format: Format::R32_SFLOAT,
                    size: (SIZE, SIZE),
                    topology: PrimitiveTopology::TRIANGLE_LIST,
                    vertices: (0, 3),
                    indices: &[],
                });
                let wrong: Vec<_> = texels
                    .iter()
                    .enumerate()
                    .map(|(index, bits)| (index, f32::from_bits(*bits)))
                    .filter(|(_, found)| *found != *wanted as f32)
                    .collect();
                println!("{case}, wave {wave}, run {run}: {} wrong", wrong.len());
                for (index, bits) in wrong.iter().take(4) {
                    println!("  pixel {index}: {bits}, not {wanted}");
                }
                total += texels.len();
                wrong_total += wrong.len();
            }
        }
    }
    println!("{total} pixels, {wrong_total} wrong");
    assert_eq!(wrong_total, 0);
}
