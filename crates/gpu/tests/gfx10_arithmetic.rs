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
use gfx10_device::{COVER, Device, Draw, enabled, user_words};
use gfx10_outcome::{Outcome, agrees};
use gfx10_support::compare::Program;
use gfx10_support::more_cases::MORE;
use gfx10_support::operations::{CASES, Case, EDGES, PREPARE, inputs};
use gfx10_support::packed_cases::{HALVES, INTEGERS, MEASURED, MEASURED_FORMS, MIXED};
use gfx10_support::sdwa_cases::SDWA;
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
            indices: &[],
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
    for case in CASES.iter().chain(&MORE).chain(&SDWA).chain(&MIXED) {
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

/// Packed and mixed 16-bit results: each half as the interpreter has it (NaN halves are any
/// NaN), integer halves bit for bit.
#[test]
fn every_packed_operation_gives_the_interpreters_halves_on_the_device() {
    let Some(mut runner) = runner() else {
        return;
    };
    let mut failures = Vec::new();
    let kinds = [(&HALVES[..], true), (&INTEGERS[..], false)];
    for (case, float) in kinds
        .iter()
        .flat_map(|(cases, float)| cases.iter().map(|c| (c, *float)))
    {
        let outcomes = runner.run(case);
        let is = |expected: u32, drawn: u32| match float {
            true => gfx10_support::same_halves(expected, drawn),
            false => expected == drawn,
        };
        let wrong: Vec<_> = outcomes
            .iter()
            .filter(|one| !is(one.console, one.drawn))
            .collect();
        println!(
            "{}: {} inputs, {} wrong",
            case.name,
            outcomes.len(),
            wrong.len()
        );
        for one in wrong.iter().take(3) {
            let (input, console, drawn) = (one.input, one.console, one.drawn);
            println!("  {input:08x?}: {console:08x} on the console, {drawn:08x} drawn");
        }
        if !wrong.is_empty() {
            failures.push(case.name);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

/// The console's measured `v_fma_mixlo_f16` rows, one draw each from user data.
#[test]
fn mixed_halves_are_the_consoles_on_the_device() {
    let Some(mut runner) = runner() else {
        return;
    };
    let mut wrong = 0;
    for [a, b, c, form, expected] in MEASURED {
        let words = [&PREPARE[..], &MEASURED_FORMS[form as usize], &EXPORT].concat();
        let program = Program::new(binary(ShaderStage::Pixel, &words, 3, UINT_16));
        let drawn = runner.draw(&program, &[a, b, c], Format::R16G16_UINT, 1)[0];
        if drawn != expected | (c & 0xffff_0000) {
            wrong += 1;
            println!("  {a:08x} {b:08x} {c:08x} form {form}: {expected:04x}, {drawn:08x} drawn");
        }
    }
    println!("measured rows: {wrong} of {} differ", MEASURED.len());
    assert_eq!(wrong, 0);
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
