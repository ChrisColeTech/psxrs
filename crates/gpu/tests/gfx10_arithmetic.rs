//! Each gfx10 operation, translated and run on physical device 1, against the interpreter of
//! `crates/shader`'s tests, on edge inputs. Opt-in: `PSXRS_VULKAN=1`. `llvm-mc
//! -mcpu=gfx1013` assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "support/gfx10_outcome.rs"]
mod gfx10_outcome;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_device::{Device, Draw, enabled, user_words};
use gfx10_outcome::{Outcome, agrees};
use gfx10_support::compare::Program;
use gfx10_support::operations::{CASES, Case, EDGES, PREPARE, inputs};
use gpu::model;
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// `SPI_PS_INPUT_ENA`: the weights (v0, v1), then position x and y (v2, v3).
const INPUTS: u32 = 0x302;
/// `SPI_SHADER_COL_FORMAT`: 16-bit floats, and 16-bit unsigned integers.
const FLOAT_16: u32 = 4;
const UINT_16: u32 = 7;
/// exp mrt0, v3, v3, v3, v3 done compr vm; s_endpgm
const EXPORT: [u32; 3] = [0xf800_1c0f, 0x0000_0303, 0xbf81_0000];
/// How many inputs a scalar operation is drawn with, one draw each: every 31st.
const SCALAR_STEP: usize = 31;

/// One triangle over the whole target: the toolkit's prologue, then corners (-1, 1), (-1, -3)
/// and (3, 1).
const COVER: [u32; 29] = [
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

/// Sets v0, v1 and v2 to the edges whose numbers are the pixel's row, its column, and
/// (row + column) & 31, as `inputs` has them, and v3 to v2.
fn pick_inputs() -> Vec<u32> {
    let mut words = vec![
        0x7e08_0f03, // v_cvt_u32_f32 v4, v3
        0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
        0x4a0c_0b04, // v_add_nc_u32 v6, v4, v5
        0x360c_0c9f, // v_and_b32 v6, 31, v6
        0x7e00_0280, // v_mov_b32 v0, 0, then v1 and v2
        0x7e02_0280,
        0x7e04_0280,
    ];
    for (number, edge) in EDGES.iter().enumerate() {
        // The inline integer `number`.
        let number = 128 + number as u32;
        words.extend([
            0x7e0e_02ff, // v_mov_b32 v7, edge
            *edge,
            0x7d84_0800 | number, // v_cmp_eq_u32 vcc, number, v4
            0x0200_0f00,          // v_cndmask_b32 v0, v0, v7, vcc
            0x7d84_0a00 | number, // the same for v5 and v1
            0x0202_0f01,
            0x7d84_0c00 | number, // and for v6 and v2
            0x0204_0f02,
        ]);
    }
    words.push(0x7e06_0302); // v_mov_b32 v3, v2
    words
}

fn binary(stage: ShaderStage, words: &[u32], user: usize, formats: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::graphics(vec![0; user], INPUTS);
    registers.color_formats = formats;
    ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

struct Runner {
    device: Device,
    cover: shader::CompiledShader,
}

impl Runner {
    fn draw(&mut self, program: &Program, user: &[u32], format: Format, side: u32) -> Vec<u32> {
        let pixel = &program.compiled;
        self.device.draw(Draw {
            vertex: &self.cover,
            vertex_bindings: Vec::new(),
            pixel,
            pixel_bindings: user_words(pixel, user),
            format,
            size: (side, side),
            topology: PrimitiveTopology::TRIANGLE_LIST,
            vertices: (0, 3),
        })
    }

    /// Every input with its results.
    fn run(&mut self, case: &Case) -> Vec<Outcome> {
        let format = Format::R16G16_UINT;
        // The same operation on inputs from user data, which the interpreter runs.
        let words = [&PREPARE[..], case.words, &EXPORT].concat();
        let direct = Program::new(binary(ShaderStage::Pixel, &words, 3, UINT_16));
        if case.scalar {
            let draws = inputs().step_by(SCALAR_STEP).map(|input| {
                let drawn = self.draw(&direct, &input, format, 1)[0];
                Outcome::new(&direct, input, drawn)
            });
            return draws.collect();
        }
        let words = [&pick_inputs()[..], case.words, &EXPORT].concat();
        let program = Program::new(binary(ShaderStage::Pixel, &words, 3, UINT_16));
        let texels = self.draw(&program, &[0; 3], format, EDGES.len() as u32);
        let found = inputs().zip(texels);
        let compared = found.map(|(input, drawn)| Outcome::new(&direct, input, drawn));
        compared.collect()
    }
}

fn runner() -> Option<Runner> {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return None;
    }
    let cover = binary(ShaderStage::Vertex, &COVER, 0, 0);
    let runner = Runner {
        device: Device::create(),
        cover: shader::compile(&cover).expect("the vertex program"),
    };
    println!("{}", runner.device.name);
    Some(runner)
}

#[test]
fn every_operation_gives_the_interpreters_result_on_the_device() {
    let Some(mut runner) = runner() else {
        return;
    };
    let mut failures = Vec::new();
    for case in &CASES {
        let outcomes = runner.run(case);
        let name = case.name;
        let is = |expected: u32, drawn: u32| agrees(name, case.inexact, expected, drawn);
        let differs = outcomes.iter().filter(|one| !is(one.console, one.drawn));
        // Nothing a module can declare on this device makes it flush as the console does.
        let (denormal, wrong): (Vec<_>, Vec<_>) =
            differs.partition(|one| one.otherwise.iter().any(|other| is(*other, one.drawn)));
        let (count, denormal) = (outcomes.len(), denormal.len());
        println!(
            "{name}: {count} inputs, {} wrong, {denormal} by a denormal",
            wrong.len()
        );
        for one in wrong.iter().take(3) {
            let (input, console, drawn) = (one.input, one.console, one.drawn);
            println!("  {input:08x?}: {console:08x} on the console, {drawn:08x} drawn");
        }
        if !wrong.is_empty() {
            failures.push(name);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

/// What a 16-bit float target gets: the first input rounded toward zero, as nearly every pixel
/// program exports it. v3 is `v_cvt_pkrtz_f16_f32 v3, v0, v1`.
#[test]
fn half_float_exports_round_toward_zero_on_the_device() {
    let Some(mut runner) = runner() else {
        return;
    };
    let words = [&pick_inputs()[..], &[0x5e06_0300], &EXPORT].concat();
    let program = Program::new(binary(ShaderStage::Pixel, &words, 0, FLOAT_16));
    let side = EDGES.len() as u32;
    let texels = runner.draw(&program, &[], Format::R16G16_SFLOAT, side);
    let mut wrong = 0;
    for (input, found) in inputs().zip(texels) {
        let halves = [input[0], input[1]].map(gfx10_support::half_toward_zero);
        let expected = halves[0] | halves[1] << 16;
        if !gfx10_support::same_halves(expected, found) {
            wrong += 1;
            if wrong <= 6 {
                println!("  {input:08x?}: {expected:08x} on hardware, {found:08x} drawn");
            }
        }
    }
    println!("half floats: {wrong} of {} differ", side * side);
    assert_eq!(wrong, 0);
}
