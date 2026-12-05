//! VOP3P (packed 16-bit math and the mixed multiply-adds) against the interpreter, which was
//! written from the ISA text and shares nothing with the translator, and the console's own
//! `v_fma_mixlo_f16` results. Every module passes `spirv-val`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::half_cases::{HALF_INEXACT, HALF_RESULTS, HALF_WORDS};
use gfx10_support::operations::{Case, PREPARE, inputs};
use gfx10_support::packed_cases::{HALVES, INTEGERS, MEASURED, MEASURED_FORMS, MIXED};
use gfx10_support::world::World;
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

/// `exp mrt0, v3, off, off, off done vm`, then `exp mrt0, v3, v3 done compr vm`; `s_endpgm`.
const EXPORT: [u32; 3] = [0xf800_1801, 0x0000_0003, 0xbf81_0000];
const EXPORT_HALVES: [u32; 3] = [0xf800_1c0f, 0x0000_0303, 0xbf81_0000];
const RED_32: u32 = 1;
const FLOAT_16: u32 = 4;
const UINT_16: u32 = 7;

fn pixel(words: &[u32], format: u32, export: &[u32]) -> ShaderBinary {
    let mut registers = ShaderRegisters::graphics(vec![0; 3], 0);
    registers.color_formats = format;
    let words = [&PREPARE[..], words, export].concat();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Pixel,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// Compares over the edge inputs and checks that the results differ.
fn check(cases: &[Case], format: u32, export: &[u32]) {
    for case in cases {
        let program = Program::new(pixel(case.words, format, export));
        let name = case.name;
        assert!(
            support::spirv_val(&program.compiled.spirv),
            "{name}: spirv-val"
        );
        let mut world = World::new(0, 3);
        let mut seen = std::collections::BTreeSet::new();
        for input in inputs() {
            world.user_data = input.to_vec();
            match program.compare(&world) {
                Ok(agreement) => seen.insert(format!("{:?}", agreement.exports)),
                Err(difference) => panic!("{name} on {input:08x?}: {difference}"),
            };
        }
        assert!(seen.len() > 1, "{name}: one result for every input");
    }
}

#[test]
fn mixed_float_results_agree_with_the_interpreter() {
    check(&MIXED, RED_32, &EXPORT);
}

#[test]
fn half_results_agree_with_the_interpreter() {
    check(&HALVES, FLOAT_16, &EXPORT_HALVES);
}

#[test]
fn integer_halves_agree_with_the_interpreter() {
    check(&INTEGERS, UINT_16, &EXPORT_HALVES);
}

/// 16-bit float operations: halves picked by `op_sel` or SDWA, modifiers on the 16-bit sign,
/// the other half kept outside SDWA.
#[test]
fn half_float_operations_agree_with_the_interpreter() {
    check(&HALF_RESULTS, FLOAT_16, &EXPORT_HALVES);
    check(&HALF_WORDS, RED_32, &EXPORT);
    check(&HALF_INEXACT, FLOAT_16, &EXPORT_HALVES);
}

/// The console's rows round the exact product-sum once: rounding the 32-bit sum instead
/// gets the ties (`0x3f801000` plus a tiny product) wrong.
#[test]
fn mixed_half_results_are_the_consoles() {
    for [a, b, c, form, expected] in MEASURED {
        let words = MEASURED_FORMS[form as usize];
        let program = Program::new(pixel(&words, RED_32, &EXPORT));
        let mut world = World::new(0, 3);
        world.user_data = vec![a, b, c];
        let interpreted = program.interpreted(&world, true)[0];
        assert_eq!(
            interpreted & 0xffff,
            expected,
            "{a:08x} {b:08x} {c:08x} form {form}"
        );
        assert_eq!(interpreted >> 16, c >> 16, "the high half is kept");
        if let Err(difference) = program.compare(&world) {
            panic!("{a:08x} {b:08x} {c:08x} form {form}: {difference}");
        }
    }
}

/// A product too small for any 32-bit float still breaks a tie: 1 + 2^-11 plus or minus
/// 2^-250 (not a console row; the interpreter's sum is exact).
#[test]
fn a_vanishing_product_breaks_a_tie() {
    let program = Program::new(pixel(&MEASURED_FORMS[0], RED_32, &EXPORT));
    for (b, expected) in [(0x0100_0000, 0x3c01), (0x8100_0000, 0x3c00), (0, 0x3c00)] {
        let mut world = World::new(0, 3);
        world.user_data = vec![0x0100_0000, b, 0x3f80_1000];
        assert_eq!(program.interpreted(&world, false)[0] & 0xffff, expected);
        if let Err(difference) = program.compare(&world) {
            panic!("{b:08x}: {difference}");
        }
    }
}

#[test]
fn a_negated_or_clamped_integer_half_is_refused() {
    // v_pk_add_i16 v3, v0, v1 neg_lo:[0,1] neg_hi:[0,1]
    let words = [0xcc02_4203, 0x5a02_0300];
    let error = compile(&pixel(&words, UINT_16, &EXPORT_HALVES)).expect_err("refused");
    assert!(error.to_string().contains("16-bit integers"), "{error}");
}
