//! gfx7 operations, translated and run on physical device 1, against AMD's "Sea Islands Series
//! Instruction Set Architecture", revision 1.3 (docs/waves/RDNA.md, "The gfx7 check"). Opt-in:
//! `PSXRS_VULKAN=1`. `llvm-mc -mcpu=bonaire` assembled the words.
//!
//! No input or result here is a 32-bit denormal: whether a PS4 program flushes them is in its
//! float mode, which is not an input of the translator.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/gfx7_cases.rs"]
mod gfx7_cases;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx7_cases::{CASES, FRACT, inputs, open};
use gfx10_device::{Bindings, COVER, Device, Draw, buffer, enabled, user_words};
use gfx10_support::{half_to_float, half_toward_zero, same_halves};
use gpu::model;
use shader::{CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

/// v0 = s0, v1 = s1, v2 = s2.
const PREPARE: [u32; 3] = [0x7e00_0200, 0x7e02_0201, 0x7e04_0202];
/// exp mrt0, v3, off, off, off done vm; s_endpgm. Then the same for two packed halves.
const EXPORT: [u32; 3] = [0xf800_1801, 0x0000_0003, 0xbf81_0000];
const EXPORT_HALVES: [u32; 3] = [0xf800_1c0f, 0x0000_0303, 0xbf81_0000];
/// v_cvt_pkrtz_f16_f32 v3, v0, v1
const PACK: u32 = 0x5e06_0300;

/// `preserves` is whether the device keeps NaN, infinity and -0.0, as a draw says it.
fn program(
    stage: ShaderStage,
    generation: Generation,
    (words, user_data): (&[u32], Vec<u32>),
    preserves: Option<bool>,
) -> CompiledShader {
    let mut registers = ShaderRegisters::graphics(user_data, 0);
    registers.preserves_special_floats = preserves;
    compile(&ShaderBinary {
        generation,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    })
    .unwrap_or_else(|error| panic!("{error}"))
}

struct Runner {
    device: Device,
    cover: CompiledShader,
}

impl Runner {
    fn new() -> Option<Self> {
        if !enabled() {
            println!("skipped: set PSXRS_VULKAN=1");
            return None;
        }
        let device = Device::create();
        println!("{}", device.name);
        let (stage, generation) = (ShaderStage::Vertex, Generation::Gfx10);
        let cover = program(stage, generation, (&COVER, Vec::new()), None);
        Some(Self { device, cover })
    }

    fn draw(&mut self, pixel: &CompiledShader, input: [f32; 3], format: Format) -> u32 {
        let words = user_words(pixel, &input.map(f32::to_bits));
        self.draw_with(pixel, words, format)
    }

    fn draw_with(
        &mut self,
        pixel: &CompiledShader,
        pixel_bindings: Bindings,
        format: Format,
    ) -> u32 {
        self.device.draw(Draw {
            vertex: &self.cover,
            vertex_bindings: Vec::new(),
            pixel,
            pixel_bindings,
            format,
            size: (1, 1),
            topology: PrimitiveTopology::TRIANGLE_LIST,
            vertices: (0, 3),
            indices: &[],
        })[0]
    }
}

/// A gfx7 pixel program: the inputs, the operation, then an export.
fn pixel(operation: &[u32], export: &[u32], preserves: Option<bool>) -> CompiledShader {
    let words = [&PREPARE[..], operation, export].concat();
    let (stage, generation) = (ShaderStage::Pixel, Generation::Gfx7);
    program(stage, generation, (&words, vec![0; 3]), preserves)
}

/// The same bits, where any NaN is as good as another. Zeros keep their sign.
fn equal(left: f32, right: f32) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}

/// The operations that differ from the ISA.
fn failures(runner: &mut Runner, preserves: Option<bool>) -> Vec<&'static str> {
    let mut failures = Vec::new();
    for (name, words, result) in CASES {
        let pixel = pixel(words, &EXPORT, preserves);
        let (mut checked, mut wrong) = (0, 0);
        for input in inputs() {
            let expected = result(input);
            if open(name, expected) {
                continue;
            }
            let found = f32::from_bits(runner.draw(&pixel, input, Format::R32_SFLOAT));
            checked += 1;
            if !equal(expected, found) {
                wrong += 1;
                if wrong <= 4 {
                    println!("  {name} of {input:?}: {expected:?}, not {found:?}");
                }
            }
        }
        println!("{name}, {preserves:?}: {wrong} of {checked} wrong");
        if wrong != 0 {
            failures.push(name);
        }
    }
    failures
}

/// With the mode, every result is the ISA's. Without it, a module still works, but a driver
/// may change the one sequence that depends on it.
#[test]
fn operations_give_the_isas_results_for_nan_infinity_and_signed_zero() {
    let Some(mut runner) = Runner::new() else {
        return;
    };
    let without = failures(&mut runner, Some(false));
    let with = failures(&mut runner, Some(true));
    let fraction = pixel(FRACT, &EXPORT, Some(true));
    let tiny = runner.draw(&fraction, [-1e-30, 0.0, 0.0], Format::R32_SFLOAT);
    println!("not judged: v_fract_f32 of -1e-30 gives 0x{tiny:08x}");
    assert!(with.is_empty(), "{with:?}");
    assert!(
        without.iter().all(|name| *name == "a limited fraction"),
        "{without:?}"
    );
}

/// A pixel program's buffer that is only read. `shader`'s tests check that it is marked so.
#[test]
fn a_buffer_is_read() {
    let Some(mut runner) = Runner::new() else {
        return;
    };
    // s_buffer_load_dword s4, s[0:3], 0x0; v_mov_b32 v3, s4
    let words = [&[0xc202_0100, 0x7e06_0204][..], &EXPORT].concat();
    let descriptor = vec![0, 4 << 16, 1, 0];
    let (stage, generation) = (ShaderStage::Pixel, Generation::Gfx7);
    let pixel = program(stage, generation, (&words, descriptor), None);
    let bindings = vec![buffer(&pixel, &[2.5_f32.to_bits()])];
    let found = runner.draw_with(&pixel, bindings, Format::R32_SFLOAT);
    assert_eq!(f32::from_bits(found), 2.5);
}

/// `v_cvt_pkrtz_f16_f32`, exported as it is, and read back with `v_cvt_f32_f16`.
#[test]
fn packed_halves_are_rounded_toward_zero() {
    let Some(mut runner) = Runner::new() else {
        return;
    };
    let exported = pixel(&[PACK], &EXPORT_HALVES, None);
    // v_cvt_f32_f16 v3, v3
    let used = pixel(&[PACK, 0x7e06_1703], &EXPORT, None);
    let (mut checked, mut wrong) = (0, [0, 0]);
    for input in inputs() {
        let halves = [input[0], input[1]].map(|value| half_toward_zero(value.to_bits()));
        let expected = halves[0] | halves[1] << 16;
        let found = runner.draw(&exported, input, Format::R16G16_SFLOAT);
        checked += 1;
        wrong[0] += usize::from(!same_halves(expected, found));
        let found = f32::from_bits(runner.draw(&used, input, Format::R32_SFLOAT));
        wrong[1] += usize::from(!equal(half_to_float(halves[0]), found));
    }
    println!("packed halves of {checked}: {wrong:?} wrong when exported and when read");
    assert_eq!(wrong, [0, 0]);
}
