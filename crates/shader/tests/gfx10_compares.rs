//! The 32-bit compares that write a mask, and `v_subrev_f32`: each decodes to LLVM's name and
//! lowers to a record the translator has a rule for. `llvm-mc -mcpu=gfx1013
//! -mattr=+wavefrontsize64` assembled the words (`vcc, v1, v2`; `v0, v1, v2`).
#![allow(clippy::expect_used, clippy::panic)]

use shader::gfx10::WaveSize;
use shader::{disassemble_gfx10, has_translation, lower_gfx10};

const FLOAT: [&str; 16] = [
    "f", "lt", "eq", "le", "gt", "lg", "ge", "o", "u", "nge", "nlg", "ngt", "nle", "neq", "nlt",
    "tru",
];
const INTEGER: [&str; 8] = ["f", "lt", "eq", "le", "gt", "ne", "ge", "t"];

fn check(word: u32, name: &str) {
    let decoded = disassemble_gfx10(WaveSize::Wave64, &word.to_le_bytes());
    let decoded = decoded.unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(decoded[0].mnemonic(), name);
    let record = lower_gfx10(&decoded[0]).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(has_translation(&record), "{name}");
}

#[test]
fn every_32_bit_compare_that_writes_a_mask_has_a_rule() {
    for (number, outcome) in (0..).zip(FLOAT) {
        check(0x7c00_0501 | number << 17, &format!("v_cmp_{outcome}_f32"));
    }
    for (base, kind) in [(0x7d00_0501, "i32"), (0x7d80_0501, "u32")] {
        for (number, outcome) in (0..).zip(INTEGER) {
            check(base | number << 17, &format!("v_cmp_{outcome}_{kind}"));
        }
    }
    check(0x0a00_0501, "v_subrev_f32");
}

/// `v_cmp_le_f32_sdwa s[0:1], v1, v2` with whole dwords: its own SDWA form.
#[test]
fn a_compare_in_sdwa_form_to_a_scalar_pair_has_a_rule() {
    let bytes = [0xf9, 0x04, 0x06, 0x7c, 0x01, 0x80, 0x06, 0x06];
    let decoded = disassemble_gfx10(WaveSize::Wave64, &bytes).expect("decodes");
    assert_eq!(decoded[0].mnemonic(), "v_cmp_le_f32");
    let record = lower_gfx10(&decoded[0]).expect("lowers");
    assert!(has_translation(&record));
}
