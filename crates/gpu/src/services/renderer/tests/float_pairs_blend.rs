#![allow(clippy::expect_used)]

use super::equation;
use crate::model::Registers;

const AT: u64 = 0x99_7778_0000;
const INFO: u32 = 0xa31c;
const TARGET_MASK: u32 = 0xa08e;
const SHADER_MASK: u32 = 0xa08f;
const BLEND: u32 = 0xa1e0;
const ON: u32 = 1 << 30;
const SEPARATE: u32 = 1 << 29;
const BYPASS: u32 = 1 << 16;

/// The blend control word: colour source factor, function and target factor, then alpha's.
fn control(color: (u32, u32, u32), alpha: (u32, u32, u32)) -> u32 {
    let word = |(source, function, target): (u32, u32, u32)| source | function << 5 | target << 8;
    ON | word(color) | word(alpha) << 16
}

fn registers(writes: &[(u32, u32)]) -> Registers {
    let plain = [
        (INFO, 11 << 2 | 7 << 8),
        (TARGET_MASK, 0xf),
        (SHADER_MASK, 0x3),
    ];
    let mut registers = Registers::new().expect("registers");
    for (register, value) in plain.iter().chain(writes) {
        registers.write(*register, &[*value]).expect("a register");
    }
    registers
}

/// The blend is drawn, with the device's blending off.
fn drawn(writes: &[(u32, u32)]) {
    let blend = equation(&registers(writes), AT).expect("drawn");
    assert!(!blend.enabled, "{writes:x?}: blending is off on the device");
}

/// Run 46's blend (`0x40000504`): source alpha, add, one minus source alpha. With alpha left
/// out of the shader mask, the source alpha is 1, so it writes the source as it is. So does
/// one, add, zero, with alpha's equation the same either way.
#[test]
fn a_blend_that_writes_the_source_is_drawn_without_blending() {
    let (alpha, one) = ((4, 0, 5), (1, 0, 0));
    assert_eq!(ON | 0x504, ON | control(alpha, (0, 0, 0)) & 0xffff);
    for color in [alpha, one] {
        drawn(&[(BLEND, ON | control(color, (0, 0, 0)) & 0xffff)]);
        for alpha_part in [alpha, one] {
            drawn(&[(BLEND, SEPARATE | control(color, alpha_part))]);
        }
    }
    // Off, bypassed, or writing neither channel: nothing is blended, whatever the equation.
    let other = control((2, 1, 8), (6, 3, 10));
    drawn(&[(BLEND, other & !ON)]);
    drawn(&[(BLEND, other), (INFO, 11 << 2 | 7 << 8 | BYPASS)]);
    drawn(&[(BLEND, other), (TARGET_MASK, 0xc)]);
}

/// Every other blend is refused, with its factors and function in the message. That includes
/// run 46's blend when the shader mask passes the program's alpha on.
#[test]
fn every_other_blend_is_refused_by_name() {
    let refused = |writes: &[(u32, u32)], color: (u32, u32, u32)| {
        let error = equation(&registers(writes), AT)
            .expect_err("refused")
            .to_string();
        let parts = [
            "a target of two 32-bit floats with 32-bit float blending, which isn't settled"
                .to_owned(),
            format!("colour {color:?}"),
            format!("({:#x}) at {AT:#x}", registers(writes).get(BLEND)),
        ];
        for part in parts {
            assert!(error.contains(&part), "{part}: {error}");
        }
    };
    let same = |color| (BLEND, control(color, color) & !SEPARATE & 0xffff | ON);
    for color in [
        (1, 0, 1),  // one, add, one
        (2, 0, 0),  // the source's colour
        (1, 0, 8),  // the target's colour
        (13, 0, 0), // the constant colour
        (19, 0, 0), // the constant alpha
        (1, 1, 0),  // subtract
        (1, 4, 0),  // subtract the other way
        (1, 2, 1),  // min
        (1, 3, 1),  // max
        (6, 0, 0),  // the target's alpha
        (10, 0, 0), // the saturated source alpha
        (0, 0, 1),  // the target as it is
    ] {
        refused(&[same(color)], color);
    }
    let alpha = (4, 0, 5);
    refused(&[same(alpha), (SHADER_MASK, 0xb)], alpha);
    // The colour writes the source, but the alpha's own equation doesn't.
    let one = (1, 0, 0);
    refused(&[(BLEND, SEPARATE | control(one, (1, 0, 1)))], one);
}
