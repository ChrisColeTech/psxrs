//! Each gfx10 operation, translated and run on physical device 1, against the interpreter of
//! `crates/shader`'s tests, on edge inputs. Opt-in: `PSXRS_VULKAN=1`. `llvm-mc
//! -mcpu=gfx1013` assembled the words.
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
use gfx10_outcome::agrees;
use gfx10_runner::{EXPORT, FLOAT_16, binary, pick_inputs, runner};
use gfx10_support::compare::Program;
use gfx10_support::half_cases::HALF_WORDS;
use gfx10_support::more_cases::MORE;
use gfx10_support::operations::{CASES, EDGES, inputs};
use gfx10_support::packed_cases::MIXED;
use gfx10_support::sdwa_cases::SDWA;
use gfx10_support::wide_cases::WIDE;
use gpu::model;
use shader::ShaderStage;

#[test]
fn every_operation_gives_the_interpreters_result_on_the_device() {
    let Some(mut runner) = runner() else {
        return;
    };
    let mut failures = Vec::new();
    let cases = CASES.iter().chain(&MORE).chain(&SDWA).chain(&WIDE);
    for case in cases.chain(&MIXED).chain(&HALF_WORDS) {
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
