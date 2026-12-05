//! gfx10's 16-bit results (VOP3P, the mixed multiply-adds and the 16-bit float operations),
//! translated and run on physical device 1, against the interpreter of `crates/shader`'s
//! tests and the console's measured `v_fma_mixlo_f16` rows. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "support/gfx10_outcome.rs"]
mod gfx10_outcome;
#[path = "support/gfx10_runner.rs"]
mod gfx10_runner;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
mod services;

use ash::vk::Format;
use gfx10_runner::{EXPORT, UINT_16, binary, runner};
use gfx10_support::compare::Program;
use gfx10_support::half_cases::{HALF_INEXACT, HALF_RESULTS};
use gfx10_support::operations::PREPARE;
use gfx10_support::packed_cases::{HALVES, INTEGERS, MEASURED, MEASURED_FORMS};
use gfx10_support::{half_to_float, same_halves};
use gpu::model;
use shader::ShaderStage;

/// Whether one half of an inexact result is the expected 16-bit float or its neighbour either
/// way; sine and cosine as Vulkan bounds them, 2^-11 from the value.
fn near(name: &str, expected: u32, drawn: u32) -> bool {
    (0..2).all(|half| {
        let [e, d] = [expected, drawn].map(|word| word >> (16 * half) & 0xffff);
        let circle = name.starts_with("v_sin") || name.starts_with("v_cos");
        same_halves(e << (16 * half), d << (16 * half))
            || e.abs_diff(d) == 1
            || (circle && (half_to_float(e) - half_to_float(d)).abs() <= 1.0 / 2048.0)
    })
}

/// Each half as the interpreter has it (NaN halves are any NaN), integer halves bit for bit.
#[test]
fn every_16_bit_result_is_the_interpreters_on_the_device() {
    let Some(mut runner) = runner() else {
        return;
    };
    let mut failures = Vec::new();
    let cases = HALVES.iter().chain(&HALF_RESULTS).chain(&HALF_INEXACT);
    for case in cases.chain(&INTEGERS) {
        let outcomes = runner.run(case);
        let integer = INTEGERS.iter().any(|one| one.name == case.name);
        let is = |expected: u32, drawn: u32| match (integer, case.inexact) {
            (true, _) => expected == drawn,
            (false, false) => same_halves(expected, drawn),
            (false, true) => near(case.name, expected, drawn),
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
