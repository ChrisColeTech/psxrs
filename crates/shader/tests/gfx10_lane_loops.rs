//! `v_readlane_b32` after a loop of a lane mask `v_writelane_b32` spilled before it (GTA VI's
//! geometry programs, e.g. `shaders.rpf@1b476e`: EXEC spilled to lanes 19 and 20, a loop that
//! lanes leave by EXEC, EXEC read back). After the loop the reader's predicate is made of the
//! loop's variables; the loop's predicate implies the one the lane arrived with
//! (`loop_implies.rs`), so the lane was on at the write. The IR evaluated (`evaluator.rs`; the
//! interpreter has no lanes to write); a write a path skips is refused. `llvm-mc
//! -mcpu=gfx1013 -mattr=+wavefrontsize64` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::evaluator;
use gfx10_support::pixel::exporting;
use gfx10_support::world::World;
use shader::compile;

/// Lanes where s2 < s3 spill EXEC to lanes 3 and 4, count s4 up while s4 < s3 (leaving by
/// EXEC) and s4 < 5, each lane counting its own turns in v6, read EXEC back and put v6 in v0;
/// v0 is 0 elsewhere. (`s4` itself isn't read after the loop: the wave's count may differ
/// from a lane's, which `kept_words/wave_words.rs` refuses.)
const SPILLED: [u32; 24] = [
    0x7e00_0280, // v_mov_b32 v0, 0
    0x7e0c_0280, // v_mov_b32 v6, 0
    0x7e04_0202, // v_mov_b32 v2, s2
    0x7e06_0203, // v_mov_b32 v3, s3
    0x7da2_0702, // v_cmpx_lt_u32 v2, v3
    0xbf88_0011, // s_cbranch_execz END
    0xd761_0005, // v_writelane_b32 v5, exec_hi, 4
    0x0201_087f,
    0xd761_0005, // v_writelane_b32 v5, exec_lo, 3
    0x0201_067e,
    0xbe84_0380, // s_mov_b32 s4, 0
    0x7da2_0604, // FIRST: v_cmpx_lt_u32 s4, v3
    0xbf88_0004, // s_cbranch_execz OUT
    0x4a0c_0c81, // v_add_nc_u32 v6, 1, v6
    0x8004_8104, // s_add_u32 s4, s4, 1
    0xbf0a_8504, // s_cmp_lt_u32 s4, 5
    0xbf85_fffa, // s_cbranch_scc1 FIRST
    0xd760_0006, // OUT: v_readlane_b32 s6, v5, 3
    0x0201_0705,
    0xd760_0007, // v_readlane_b32 s7, v5, 4
    0x0201_0905,
    0xbefe_0406, // s_mov_b64 exec, s[6:7]
    0x7e00_0306, // v_mov_b32 v0, v6
    0xbefe_04c1, // END: s_mov_b64 exec, -1
];

#[test]
fn a_mask_spilled_before_a_loop_is_read_after_it() {
    let compiled = compile(&exporting(&SPILLED)).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let (mut inside, mut counts) = (0, std::collections::BTreeSet::new());
    for seed in 0..256 {
        let mut world = World::new(seed, 16);
        // Small counts, so that both ways out of the loop are taken.
        world.user_data[2] %= 8;
        world.user_data[3] %= 8;
        let user = &world.user_data;
        let expected = match user[2] < user[3] {
            true => user[3].min(5),
            false => 0,
        };
        let evaluation = evaluator::run(&compiled.ir, &world);
        assert_eq!(evaluation.exports[0].1[0], Some(expected), "seed {seed}");
        inside += usize::from(expected != 0);
        counts.insert(expected);
    }
    assert!(
        inside > 16 && counts.len() == 6,
        "{inside} spilled, {counts:?}"
    );
}

#[test]
fn a_mask_spilled_on_a_path_the_read_may_skip_is_refused() {
    // s_cmp_eq_u32 s0, s1; s_cbranch_scc1 past the spills.
    let mut words = SPILLED.to_vec();
    words[5] = 0xbf88_0013;
    words.splice(6..6, [0xbf06_0100, 0xbf85_0004]);
    let error = compile(&exporting(&words))
        .expect_err("refused")
        .to_string();
    assert!(
        error.contains("written in a block this read may run without"),
        "{error}"
    );
}
