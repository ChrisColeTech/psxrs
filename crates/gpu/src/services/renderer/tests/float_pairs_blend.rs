#![allow(clippy::expect_used)]

use super::equation;
use crate::model::Registers;

const AT: u64 = 0x99_7775_0000;
const INFO: u32 = 0xa31c;
const TARGET_MASK: u32 = 0xa08e;
const SHADER_MASK: u32 = 0xa08f;
const BLEND: u32 = 0xa1e0;
const ON: u32 = 1 << 30;
const SEPARATE: u32 = 1 << 29;
const BYPASS: u32 = 1 << 16;
/// Run 47's blend: source alpha, add, one minus source alpha.
const RUN_47: u32 = ON | 0x504;

type Equation = (u32, u32, u32);

/// The blend control word: colour source factor, function and target factor, then alpha's.
fn control(color: Equation, alpha: Equation) -> u32 {
    let word = |(source, function, target): Equation| source | function << 5 | target << 8;
    ON | SEPARATE | word(color) | word(alpha) << 16
}

fn registers(writes: &[(u32, u32)]) -> Registers {
    let plain = [
        (INFO, 11 << 2 | 7 << 8),
        (TARGET_MASK, 0xf),
        (SHADER_MASK, 0xf),
    ];
    let mut registers = Registers::new().expect("registers");
    for (register, value) in plain.iter().chain(writes) {
        registers.write(*register, &[*value]).expect("a register");
    }
    registers
}

/// The device's blend for these registers, or `None` when it doesn't blend.
fn device(writes: &[(u32, u32)]) -> Option<(Equation, Equation)> {
    let blend = equation(&registers(writes), AT).expect("drawn");
    blend.enabled.then_some((blend.color, blend.alpha))
}

/// Run 46's blend with alpha masked out writes the source, so it is drawn without blending.
/// So is anything off, bypassed or writing neither channel, whatever its equation.
#[test]
fn a_blend_that_changes_nothing_is_drawn_without_blending() {
    let masked = (SHADER_MASK, 0x3);
    assert_eq!(device(&[(BLEND, RUN_47), masked]), None, "alpha is 1");
    let one = (1, 0, 0);
    assert_eq!(device(&[(BLEND, control(one, one))]), None);
    let other = control((2, 1, 8), (6, 3, 10));
    assert_eq!(device(&[(BLEND, other & !ON)]), None);
    let bypassed = (INFO, 11 << 2 | 7 << 8 | BYPASS);
    assert_eq!(device(&[(BLEND, other), bypassed]), None);
    assert_eq!(device(&[(BLEND, other), (TARGET_MASK, 0xc)]), None);
}

/// Run 47's blend is the device's, with the exported alpha. With alpha masked out, a source
/// alpha factor is 1 and the rest is blended.
#[test]
fn every_other_supported_blend_is_the_devices() {
    let run_47 = ((4, 0, 5), (4, 0, 5));
    assert_eq!(device(&[(BLEND, RUN_47)]), Some(run_47));
    for color in [
        (1, 0, 1),
        (2, 0, 8),
        (13, 1, 14),
        (19, 4, 20),
        (1, 2, 1),
        (1, 3, 1),
    ] {
        let found = device(&[(BLEND, control(color, color))]);
        assert_eq!(found, Some((color, color)), "{color:?}");
    }
    let masked = [(BLEND, control((4, 0, 1), (5, 0, 0))), (SHADER_MASK, 3)];
    assert_eq!(device(&masked), Some(((1, 0, 1), (0, 0, 0))));
}

/// What reads the target's alpha, and min or max with factors, are refused in either
/// equation.
#[test]
fn what_reads_the_targets_alpha_is_refused_by_name() {
    let refused = |color: Equation, alpha: Equation, part: &str| {
        let writes = [(BLEND, control(color, alpha))];
        let error = equation(&registers(&writes), AT).expect_err(part);
        let at = format!("({:#x}) at {AT:#x}", control(color, alpha));
        for part in ["a target of two 32-bit floats with", part, &at] {
            assert!(error.to_string().contains(part), "{part}: {error}");
        }
    };
    let one = (1, 0, 0);
    for factor in [6, 7, 10] {
        let part = format!("a blend factor ({factor}) of the target's alpha");
        refused((factor, 0, 0), one, &part);
        refused((1, 0, factor), one, &part);
        refused(one, (factor, 0, 1), &part);
    }
    let part = "min or max with factors other than one";
    for function in [2, 3] {
        refused((4, function, 1), one, part);
        refused((1, function, 0), one, part);
        refused(one, (1, function, 2), part);
    }
}
