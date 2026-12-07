//! A wave of 32's OR over its lanes (`translate/gfx10/lanes/reduce.rs`, GTA VI's
//! `shaders.rpf@8c17385` at 0xc48): the module ORs each row with one subgroup operation and
//! declares maximal reconvergence; any other shape is left to the rules an instruction at a
//! time, which refuse it here. The device run against the ISA's answer is `gpu
//! gfx10_wave_or`. `llvm-mc -mcpu=gfx1013 -mattr=+wavefrontsize32` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::or_program::{self, BODY};
use shader::{ShaderBinary, SubgroupOp, ValueKind, compile_dispatch};

/// A change to the program's words.
type Change = fn(&mut Vec<u32>);

/// The program with its body changed by `change`.
fn changed(change: impl Fn(&mut Vec<u32>)) -> ShaderBinary {
    let mut binary = or_program::binary(64);
    let mut words = or_program::words();
    change(&mut words);
    binary.code = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    binary
}

#[test]
fn a_wave_or_is_one_subgroup_operation_a_row() {
    let module = compile_dispatch(&or_program::binary(64)).unwrap_or_else(|e| panic!("{e}"));
    let values = &module.program().values;
    let ors = values
        .iter()
        .filter(|it| matches!(it.kind, ValueKind::Subgroup(SubgroupOp::Or, _)));
    assert_eq!(ors.count(), 2, "one for each row");
    let spirv = module.words_to_validate();
    // `OpExecutionMode %main MaximallyReconvergesKHR`.
    let mode = spirv
        .windows(3)
        .any(|it| it[0] == 0x0003_0010 && it[2] == 6023);
    assert!(mode, "maximal reconvergence is declared");
    assert!(support::spirv_val(spirv), "spirv-val is required");
}

#[test]
fn the_isa_answer_has_every_row_and_turn() {
    let expected = or_program::expected(64);
    // Thread 7 is on for all 6 turns, and the first lane on is 1, then 2 to 6; thread 1 is
    // on for the first turn only; thread 0 never.
    assert_eq!(expected[12 * 7 + 2], Some(1 + 2 + 3 + 4 + 5 + 6));
    assert_eq!(expected[12 + 2], Some(1));
    assert_eq!(expected[..3], [Some(0); 3]);
    // In its one turn, every lane of the first row but 0 and 8 is on.
    let first_turn = 0xffff & !(1 << 0 | 1 << 8);
    assert_eq!(expected[12], Some(first_turn));
}

#[test]
fn another_shape_is_left_to_the_rules_that_refuse_it() {
    let shapes: [(&str, Change); 3] = [
        // row_shr:3 for row_shr:2.
        ("a shift", |words| words[16] = 0xff01_1304),
        // v_readlane_b32 s9, v4, 30 for lane 31.
        ("a lane", |words| words[25] = 0x0201_3d04),
        // v_cndmask_b32 v4, 1, v1, vcc_lo: the lanes off add 1.
        ("an identity", |words| words[12] = 0x0208_0281),
    ];
    assert_eq!(BODY[16], 0xff01_1204);
    assert_eq!(BODY[25], 0x0201_3f04);
    assert_eq!(BODY[12], 0x0208_0280);
    for (name, change) in shapes {
        let error = compile_dispatch(&changed(change))
            .expect_err(name)
            .to_string();
        assert!(
            error.contains("another lane") || error.contains("lanes"),
            "{name}: {error}"
        );
    }
}
