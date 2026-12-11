//! A scalar op reads a gfx7 wave-64 vector condition as the 32-bit integer mask it holds on the
//! console (`translate/kept_words.rs`, `backend/spirv/wave_mask.rs`). `llvm-mc -mcpu=bonaire`
//! assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage, SubgroupOp, ValueKind,
    compile_dispatch,
};

const USER_WORDS: usize = 16;

/// `v_cmp_lt_f32 vcc, v1, v2` then `s_mul_i32 vcc_lo, vcc_lo, 16`.
const COMPARE: u32 = 0x7c02_0501;
const MUL_MASK: u32 = 0x936a_6a90;

fn binary(words: &[u32]) -> ShaderBinary {
    let words = words.iter().chain(&[0xbf81_0000]); // s_endpgm
    let mut registers = ShaderRegisters::compute(vec![0; USER_WORDS]);
    registers.workgroup_size = [64, 1, 1];
    registers.wave_size = 64;
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: words.flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// A scalar op reads VCC's low 32 lanes as one integer the whole wave shares: the check keeps
/// the dispatch, the module holds one `WaveMask`, and its words validate.
#[test]
fn a_scalar_op_reads_vcc_as_the_integer_mask() {
    let module = compile_dispatch(&binary(&[COMPARE, MUL_MASK])).expect("compiles");
    let masks = module
        .program()
        .values
        .iter()
        .filter(|value| matches!(value.kind, ValueKind::WaveMask { .. }));
    assert_eq!(masks.count(), 1, "the read must become one WaveMask");
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
    let size = DispatchSize::Groups([1; 3]);
    support::dispatch::run(&module, size, &[0; USER_WORDS], |_| ()).expect("the dispatch checks");
}

/// A loop whose exit is a scalar branch on VCC, with a scalar op reading VccLo as an integer
/// inside: the `WaveMask` read and the branch's vote each cross the wave's two subgroups, so the
/// loop must turn together. A scalar branch on VCC (a scalar register) is wave-uniform, so the
/// loop does turn together and the dispatch is kept (`translate/shared_loops.rs`).
const LOOP: [u32; 6] = [
    0xbe80_0380, // s_mov_b32 s0, 0
    0x7e02_0300, // loop: v_mov_b32 v1, v0
    0x7d88_0300, // v_cmp_gt_u32 vcc, v0, v1
    0xbf86_0002, // s_cbranch_vccz out
    0x936a_906a, // s_mul_i32 vcc_lo, vcc_lo, 16
    0xbf82_fffb, // s_branch loop
];

#[test]
fn a_vcc_word_read_inside_a_loop_is_kept() {
    let module = compile_dispatch(&binary(&LOOP)).expect("compiles");
    let masks = module
        .program()
        .values
        .iter()
        .filter(|value| matches!(value.kind, ValueKind::WaveMask { .. }));
    assert!(masks.count() >= 1, "the read must become a WaveMask");
    let votes = module
        .program()
        .values
        .iter()
        .filter(|value| matches!(value.kind, ValueKind::Subgroup(SubgroupOp::AnyInWave, _)));
    assert_eq!(votes.count(), 1, "the branch must become one wave vote");
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
    let size = DispatchSize::Groups([1; 3]);
    support::dispatch::run(&module, size, &[0; USER_WORDS], |_| ()).expect("the dispatch checks");
}
