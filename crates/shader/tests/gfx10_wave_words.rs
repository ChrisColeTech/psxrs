//! Scalar words the wave may hold another value of: a scalar written where the followed lane
//! was off while other lanes ran the write. In a wave of 32 of a compute program, scalars
//! follow the wave (`translate/kept_words/wave_follow.rs`): such a write is guarded by
//! `OpGroupNonUniformAny`, and a loop's scalar variables come from the invocation that turned
//! the most (the device proof is `gpu gfx10_wave_or`, its turn counter v6). Elsewhere (here, a
//! wave of 64) such a read is refused (`wave_words.rs`); under an SCC branch (the wave's way),
//! or inside the writing block, it isn't. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::or_program;
use gfx10_support::shared_program::{PLACE, S_ENDPGM, store};
use shader::{DispatchModule, ShaderBinary, SubgroupOp, ValueKind, compile_dispatch};

const REFUSAL: &str = "the wave's word may differ from the lane's";

/// A compute program (v0 the thread's number) in waves of `wave`: v1 = 0, s5 = 3, v2 = s2,
/// v3 = s3, s[10:11] = EXEC; the test and its branch past `s_mov_b32 s5, 7`; EXEC back;
/// v1 = s5; v1 stored.
fn branch(test: [u32; 2], wave: u32) -> ShaderBinary {
    let body = [
        0x7e02_0280,
        0xbe85_0383,
        0x7e04_0202,
        0x7e06_0203,
        0xbe8a_047e,
        test[0],
        test[1],
        0xbe85_0387,
        0xbefe_040a,
        0x7e02_0205,
    ];
    let mut binary = or_program::binary(64);
    binary.registers.wave_size = wave;
    let words = body.iter().chain(&PLACE).copied().chain(store(0, 1));
    let words: Vec<u32> = words.chain([S_ENDPGM]).collect();
    binary.code = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    binary
}

/// `v_cmpx_lt_u32 v0, v3`, `s_cbranch_execz`: the lane's way, by its thread number.
const BY_EXEC: [u32; 2] = [0x7da2_0700, 0xbf88_0001];
/// `s_cmp_lt_u32 s2, s3`, `s_cbranch_scc0`: the wave's way.
const BY_SCC: [u32; 2] = [0xbf0a_0302, 0xbf84_0001];
/// `v_cmp_gt_u32 vcc, 5, v0`, `s_cbranch_vccz`: lanes 0-4 set, the others clear.
const BY_VCC: [u32; 2] = [0x7d88_0085, 0xbf86_0001];

fn subgroup_ops(module: &DispatchModule, op: SubgroupOp) -> usize {
    let values = module.program().values.iter();
    values
        .filter(|it| matches!(it.kind, ValueKind::Subgroup(found, _) if found == op))
        .count()
}

#[test]
fn a_loop_s_count_follows_the_wave_in_a_wave_of_32() {
    let module = compile_dispatch(&or_program::binary(64)).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        subgroup_ops(&module, SubgroupOp::UnsignedMaximum) >= 1,
        "the turns"
    );
    assert!(
        subgroup_ops(&module, SubgroupOp::Any) >= 1,
        "the guarded writes"
    );
}

#[test]
fn a_scalar_written_where_lanes_were_off_follows_the_wave_or_is_refused() {
    let module = compile_dispatch(&branch(BY_EXEC, 32)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(subgroup_ops(&module, SubgroupOp::Any), 1, "s_mov_b32 s5, 7");
    let error = compile_dispatch(&branch(BY_EXEC, 64)).expect_err("refused");
    assert!(error.to_string().contains(REFUSAL), "{error}");
}

#[test]
fn a_scalar_written_on_the_wave_s_way_is_read_after_the_block() {
    compile_dispatch(&branch(BY_SCC, 64)).unwrap_or_else(|error| panic!("{error}"));
    // GTA VI's first dispatch (`shaders.rpf@9e93be9`, hash 373d02fd) in a wave of 64:
    // `s_mov_b32 s0, 1.0` under `s_cbranch_vccz` on a VCC that may differ between lanes. The
    // console runs the block in every lane once one lane's bit is set (`gfx10_vccz`): refused.
    let error = compile_dispatch(&branch(BY_VCC, 64)).expect_err("refused");
    assert!(error.to_string().contains(REFUSAL), "{error}");
    // Read in the writing block itself: v1 = s5 before EXEC is put back.
    let mut binary = branch([BY_EXEC[0], 0xbf88_0002], 64);
    let (first, second) = (8 * 4, 9 * 4);
    let moved: Vec<u8> = binary.code[first..second].to_vec();
    binary.code.copy_within(second..second + 4, first);
    binary.code[second..second + 4].copy_from_slice(&moved);
    compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
}
