//! The operations W-BUFFERS added, and lane masks in waves of 32, against the interpreter,
//! which was written from the ISA text and shares nothing with the translator. Every module
//! passes `spirv-val`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::more_cases::MORE;
use gfx10_support::operations::{PREPARE, inputs};
use gfx10_support::scalar_cases::{EXEC, LOGIC, SECOND, exec_case, logic_case};
use gfx10_support::sdwa_cases::SDWA;
use gfx10_support::wide_cases::WIDE;
use gfx10_support::world::World;
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

/// `exp mrt0, v3, off, off, off done vm`, `s_endpgm`.
const EXPORT: [u32; 3] = [0xf800_1801, 0x0000_0003, 0xbf81_0000];
const RED_32: u32 = 1;

fn pixel(words: &[u32], lanes: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::graphics(vec![0; 3], 0);
    registers.color_formats = RED_32;
    registers.wave_size = lanes;
    let words = [&PREPARE[..], words, &EXPORT].concat();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Pixel,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// Compares over the edge inputs and checks that the results differ.
fn check(name: &str, words: &[u32], lanes: u32) {
    let program = Program::new(pixel(words, lanes));
    assert!(
        support::spirv_val(&program.compiled.spirv),
        "{name}: spirv-val is required"
    );
    let mut world = World::new(0, 3);
    let mut seen = std::collections::BTreeSet::new();
    for input in inputs() {
        world.user_data = input.to_vec();
        match program.compare(&world) {
            Ok(agreement) => seen.insert(format!("{:?}", agreement.exports)),
            Err(difference) => panic!("{name} ({lanes} lanes) on {input:08x?}: {difference}"),
        };
    }
    assert!(seen.len() > 1, "{name}: one result for every input");
}

#[test]
fn every_added_operation_agrees_with_the_interpreter() {
    for case in MORE.iter().chain(&WIDE) {
        check(case.name, case.words, 64);
    }
}

/// Byte and word selects, sign extension, and results placed in a part of the destination.
#[test]
fn every_sdwa_part_agrees_with_the_interpreter() {
    for case in &SDWA {
        check(case.name, case.words, 64);
    }
}

#[test]
fn every_exec_form_of_32_lanes_agrees() {
    for (name, word) in &EXEC {
        check(name, &exec_case(*word), 32);
    }
}

/// In a wave of 32 the 32-bit forms work on masks, and a mask is one register: VCC's high
/// half and the register after a mask keep their words.
#[test]
fn a_wave_of_32_keeps_its_masks_in_one_register() {
    for (name, word) in &LOGIC {
        check(name, &logic_case(*word), 32);
    }
    // s_mov_b32 vcc_hi, s0; vcc_lo = v0 < v1; v3 = vcc_hi.
    let high = [0xbeeb_0300, 0x7c02_0300, 0x7e06_026b];
    check("vcc_hi", &high, 32);
    // s_mov_b32 s9, s0; s8 = v0 <= v2; v3 = s9.
    let after = [0xbe89_0300, SECOND[0], SECOND[1], 0x7e06_0209];
    check("the register after a mask", &after, 32);
    // A wave of 64 has no word there: VCC's high half, then s9, read after the mask.
    for words in [&high[..], &after] {
        let error = compile(&pixel(words, 64)).expect_err("refused").to_string();
        assert!(error.contains("which nothing has written"), "{error}");
    }
    // A mask in VCC's high half, moved and selected as a mask: v_cmp_lt_u32_sdwa vcc_hi, v0,
    // v1; s_mov_b32 s9, vcc_hi; v3 = s9 ? v2 : v0; s_cmp_lt_u32 s0, s1; s_cselect_b32 s10,
    // vcc_hi, 0; v3 = s10 ? v1 : v3.
    let saved = [
        0x7d82_02f9,
        0x0606_eb00,
        0xbe89_036b,
        0xd501_0003,
        0x0026_0500,
        0xbf0a_0100,
        0x850a_806b,
        0xd501_0003,
        0x002a_0303,
    ];
    check("a mask in VCC's high half", &saved, 32);
}

/// A switch that saves EXEC in its selector's register on one arm and reads the selector as a
/// word on the other (GTA VI's `s_and_saveexec_b32 s0` ... `s_cmp_gt_u32 s0, 1`): s_cmp_eq_u32
/// s0, s1; s_cbranch_scc0 +5; v_cmp_lt_u32 vcc_lo, v0, v2; s_and_saveexec_b32 s0, vcc_lo;
/// v3 = v0; exec = s0; s_branch +3; s_cmp_gt_u32 s0, s1; s3 = scc ? s0 : s2; v3 = s3. After
/// the arms meet, s0 is refused as a word.
#[test]
fn a_word_a_mask_replaced_on_another_arm_is_read() {
    let switch = [
        0xbf06_0100,
        0xbf84_0005,
        0x7d82_0500,
        0xbe80_3c6a,
        0x7e06_0300,
        0xbefe_0300,
        0xbf82_0003,
        0xbf08_0100,
        0x8503_0200,
        0x7e06_0203,
    ];
    check("a word a mask replaced on another arm", &switch, 32);
    let joined = [&switch[..], &[0xbf08_0100]].concat();
    let error = compile(&pixel(&joined, 32))
        .expect_err("refused")
        .to_string();
    assert!(error.contains("reads Sgpr(0) as an integer"), "{error}");
}

/// The same switch on a loop counter, which no lane rule calls the same in every lane: the
/// SCC branch is the wave's. s5 = 3; loop: s_cmp_eq_u32 s5, 1; s_cbranch_scc0 +5; the saving
/// arm as above, s_branch +1; s_add_u32 s1, s1, s0; s0 = s5; s5 -= 1; s_cmp_lg_u32 s5, 0;
/// s_cbranch_scc1 loop; v3 = s1.
#[test]
fn a_switch_on_a_loop_counter_reads_the_kept_word() {
    let switch = [
        0xbe85_0383,
        0xbf06_8105,
        0xbf84_0005,
        0x7d82_0500,
        0xbe80_3c6a,
        0x7e06_0300,
        0xbefe_0300,
        0xbf82_0001,
        0x8001_0001,
        0xbe80_0305,
        0x8085_8105,
        0xbf07_8005,
        0xbf85_fff4,
        0x7e06_0201,
    ];
    check("a switch on a loop counter", &switch, 32);
}

/// Two arms save EXEC over the selector, the third reads it (GTA VI's `s_cmp_eq_u32 2, s0`,
/// `s_cmp_gt_u32 s0, 1`, `s_cmp_eq_u32 0, s0`): s0 == s1: the saving arm as above, s_branch
/// +8; s_cmp_gt_u32 s0, s2; s_cbranch_scc0 +4; s0 = exec; v3 = v1; exec = s0; s_branch +2;
/// s_add_u32 s3, s0, s1; v3 = s3.
#[test]
fn a_word_two_masks_replaced_on_other_arms_is_read() {
    let switch = [
        0xbf06_0100,
        0xbf84_0005,
        0x7d82_0500,
        0xbe80_3c6a,
        0x7e06_0300,
        0xbefe_0300,
        0xbf82_0008,
        0xbf08_0200,
        0xbf84_0004,
        0xbe80_037e,
        0x7e06_0301,
        0xbefe_0300,
        0xbf82_0002,
        0x8003_0100,
        0x7e06_0203,
    ];
    check("a word two masks replaced on other arms", &switch, 32);
}

/// A wave of 64 copies a mask a half at a time (GTA VI's `s_mov_b32 s4, s0`, `s_mov_b32 s5,
/// s1`): v_cmp_lt_u32 vcc, v0, v2; s4 = vcc_lo; s5 = vcc_hi; v3 = s[4:5] ? v2 : v0;
/// v_cmp_lt_u32 vcc, v1, v2; s8 = vcc_lo; s9 = vcc_hi; s_cmp_eq_u32 s0, s1; s[10:11] = scc ?
/// s[8:9] : 0; v3 = s[10:11] ? v1 : v3. One half alone, or apart, is refused.
#[test]
fn a_wave_of_64_copies_a_mask_a_half_at_a_time() {
    let halves = [
        0x7d82_0500,
        0xbe84_036a,
        0xbe85_036b,
        0xd501_0003,
        0x0012_0500,
        0x7d82_0501,
        0xbe88_036a,
        0xbe89_036b,
        0xbf06_0100,
        0x858a_8008,
        0xd501_0003,
        0x002a_0303,
    ];
    check("a mask copied a half at a time", &halves, 64);
    let alone = [&halves[..2], &halves[3..]].concat();
    let apart = [&halves[..2], &[0x7e06_0300], &halves[2..]].concat();
    for words in [alone, apart] {
        let error = compile(&pixel(&words, 64))
            .expect_err("refused")
            .to_string();
        assert!(error.contains("reads VccLo as an integer"), "{error}");
    }
}

/// A word used as a mask is the lane's bit, and only a compute or mesh program knows the
/// lane's place.
#[test]
fn a_word_as_a_mask_needs_the_lanes_place() {
    // s_mov_b32 s8, 1; v_cndmask_b32_e64 v3, v0, v2, s8
    let words = [0xbe88_0381, 0xd501_0003, 0x0022_0500];
    // A pixel program's lane is the device subgroup's (shadPS4 lowers the mask with
    // `SubgroupLtMask`), so the module compiles.
    let compiled = compile(&pixel(&words, 32)).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let error = compile(&pixel(&words, 64))
        .expect_err("refused")
        .to_string();
    assert!(error.contains("holds an integer"), "{error}");
}
