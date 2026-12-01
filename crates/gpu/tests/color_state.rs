#![allow(clippy::expect_used)]

//! The colour output state the draw survey prints.

use gpu::Registers;
use gpu::model::color_state::describe;

fn registers(writes: &[(u32, &[u32])]) -> Registers {
    let mut registers = Registers::new().expect("registers");
    for (first, values) in writes {
        registers.write(*first, values).expect("write");
    }
    registers
}

#[test]
fn the_survey_names_every_field_by_its_own_bits() {
    // View (slices 3 to 5), info, attribute (2^2 samples, 2^1 fragments), then CMASK, FMASK
    // and the clear words among the rest.
    let info = 11 << 2 | 7 << 8 | 2 | 1 << 13 | 1 << 15 | 1 << 28;
    let attribute = 14 | 2 << 12 | 1 << 15;
    let target = [
        0x100,
        0,
        0,
        3 | 5 << 13,
        info,
        attribute,
        0,
        0x22,
        0,
        0x33,
        0,
        0x44,
        0x55,
    ];
    let second = [0x100, 0, 0, 0x7, 11 << 2, 0x8];
    let state = registers(&[
        (0xa318, &target),
        (0xa327, &second),
        (0xa08e, &[0x3f]),
        (0xa08f, &[0x3]),
        (0xa1c5, &[0x42]),
        (0xa1e0, &[1 << 30 | 0x504]),
        (0xa202, &[0xcc_0010]),
    ]);
    let line = describe(&state);
    for part in [
        "colour export format 0x42",
        "shader mask 0x3",
        "target mask 0x3f",
        "blend control 0 0x40000504 (enabled 1)",
        "colour control 0xcc0010 (mode 1, logic operation 0xcc)",
        "slices 3 to 5, endian swap 2, fast clear true, compression false, blend clamp true, \
         blend bypass false, simple float false, DCC true, alternate tile mode false, samples \
         2^2, fragments 2^1, CMASK at 0x2200, FMASK at 0x3300, clear words 0x44 0x55",
        "target 1 view 0x7 info 0x2c attribute 0x8",
    ] {
        assert!(line.contains(part), "{part}: {line}");
    }
    assert!(!describe(&registers(&[])).contains("target 0"), "no target");
}
